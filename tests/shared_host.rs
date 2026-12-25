// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

use anyhow::{Result, ensure};
use okhema::shared::{Change::*, *};
use rusqlite::Connection;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Fixture;
impl Host for Fixture {
    fn fence(db: &Connection) -> Result<()> {
        ensure!(
            db.query_row("select generation=1 from lease", [], |r| r
                .get::<_, bool>(0))?,
            "stale generation"
        );
        Ok(())
    }
    fn owner_label(owner: &str) -> Result<()> {
        label(owner)
    }
    fn normalize(keys: &[String]) -> Result<Vec<String>> {
        let aliases = okhema::aliases::ScopeAliases::parse(
            br#"{"groups":[["check/storage","infra/storage"]]}"#,
        )?;
        let mut result = vec![];
        for key in keys {
            result.extend(aliases.expand(key)?);
        }
        result.sort();
        result.dedup();
        Ok(result)
    }
    fn protected(k: &str) -> bool {
        k.starts_with("check/") || k == "infra/storage"
    }
    fn event_state(db: &Connection, e: &str) -> Result<(String, bool)> {
        ensure!(e == "opening", "wrong opening");
        Ok((
            "check/storage".into(),
            db.query_row("select fault from lease", [], |r| r.get(0))?,
        ))
    }
    fn verify_manual_checks(db: &Connection, _: &str) -> Result<()> {
        ensure!(
            db.query_row("select verified from lease", [], |r| r.get::<_, bool>(0))?,
            "missing evidence"
        );
        Ok(())
    }
    fn id() -> String {
        static SEQ: AtomicUsize = AtomicUsize::new(1);
        format!("id-{}", SEQ.fetch_add(1, Ordering::SeqCst))
    }
}

fn fixture() -> Result<Connection> {
    let db = Connection::open_in_memory()?;
    db.execute_batch("PRAGMA foreign_keys=on; CREATE TABLE lease(generation,verified,fault); INSERT INTO lease VALUES(1,0,1);")?;
    for sql in [
        include_str!("../src/Core/Recovery/schema.sql"),
        include_str!("../src/Core/Recovery/002.sql"),
        include_str!("../src/Core/Recovery/003.sql"),
        include_str!("../src/Core/Recovery/004.sql"),
        include_str!("../src/Core/Recovery/005.sql"),
        include_str!("../src/Core/Recovery/006.sql"),
        include_str!("../src/Core/Recovery/007.sql"),
        include_str!("../src/Core/Recovery/008.sql"),
        include_str!("../src/Core/Recovery/009.sql"),
        include_str!("../src/Core/Recovery/010.sql"),
        include_str!("../src/Core/Recovery/011.sql"),
        include_str!("../src/Core/Recovery/012.sql"),
        include_str!("../src/Core/Recovery/013.sql"),
        SCHEMA,
    ] {
        db.execute_batch(sql)?
    }
    Ok(db)
}

#[test]
fn shared_work_has_one_job_and_fails_closed_across_loss_of_generation() -> Result<()> {
    let mut db = fixture()?;
    let scopes = ["repo/one".into(), "infra/storage".into()];
    let request = || Request {
        request: "first",
        owner: "owner",
        scopes: &scopes,
        event: None,
        dispatch: None,
    };
    let Decision::Granted(id) = reserve::<Fixture>(&mut db, request())? else {
        panic!()
    };
    assert!(matches!(
        reserve::<Fixture>(&mut db, request())?,
        Decision::Existing(_)
    ));
    let other = ["check/storage".into()];
    assert!(
        reserve::<Fixture>(
            &mut db,
            Request {
                request: "second",
                owner: "two",
                scopes: &other,
                event: None,
                dispatch: None
            }
        )
        .is_err()
    );
    coordination::request::<Fixture>(
        &mut db,
        "waiting",
        "two",
        None,
        &["repo/one/a".into()],
        "handoff",
    )?;
    assert_eq!(coordination::inbox(&db, None)?[0]["state"], "waiting");
    let call = |db: &mut Connection, action| change::<Fixture>(db, &id, "owner", action, "proof");
    call(&mut db, Work)?;
    db.execute_batch(
        "INSERT INTO jobs(id,owner,brief,state) VALUES('local','other','open','active');
                      INSERT INTO scopes VALUES('local','repo/local');",
    )?;
    let extra = ["repo/free".into(), "repo/local/child".into()];
    assert!(call(&mut db, Add(&extra)).is_err());
    assert!(call(&mut db, CheckScopes(&extra[..1])).is_err());
    let keep = ["repo/one/b".into()];
    call(&mut db, Release(&scopes[..1], &keep))?;
    assert_eq!(coordination::inbox(&db, None)?[0]["state"], "ready");
    coordination::finish::<Fixture>(&mut db, "waiting", "two", "ok")?;
    assert!(call(&mut db, Check).is_err());
    assert!(call(&mut db, Release(&other, &[])).is_err());
    call(&mut db, CheckScopes(&other))?;
    call(&mut db, Begin(&keep))?;
    assert!(call(&mut db, Verify).is_err());
    call(&mut db, End(true))?;
    assert!(call(&mut db, Close).is_err());
    db.execute("UPDATE lease SET generation=2,verified=1", [])?;
    assert!(call(&mut db, Close).is_err());
    db.execute("UPDATE lease SET generation=1", [])?;
    call(&mut db, Close)?;
    assert_eq!(
        db.query_row("select count(*) from jobs where state='done'", [], |r| r
            .get::<_, i64>(0))?,
        1
    );
    Ok(())
}

#[test]
fn uncertain_launch_cannot_be_retried_or_closed_on_an_old_check() -> Result<()> {
    let mut db = fixture()?;
    let scopes = ["check/storage".into()];
    let request = || Request {
        request: "launch",
        owner: "pending",
        scopes: &scopes,
        event: Some("opening"),
        dispatch: Some("destination/digest"),
    };
    let Decision::Granted(id) = reserve::<Fixture>(&mut db, request())? else {
        panic!()
    };
    assert!(matches!(
        reserve::<Fixture>(&mut db, request())?,
        Decision::Existing(_)
    ));
    assert!(
        reserve::<Fixture>(
            &mut db,
            Request {
                dispatch: Some("different"),
                ..request()
            }
        )
        .is_err()
    );
    assert!(change::<Fixture>(&mut db, &id, "pending", Work, "proof").is_err());
    assert!(bind::<Fixture>(&mut db, &id, "thread", "").is_err());
    bind::<Fixture>(&mut db, &id, "thread", "native/readback")?;
    assert!(bind::<Fixture>(&mut db, &id, "another", "native/readback").is_err());
    change::<Fixture>(&mut db, &id, "thread", Verify, "proof")?;
    assert!(change::<Fixture>(&mut db, &id, "thread", Close, "proof").is_err());
    db.execute("UPDATE lease SET fault=0", [])?;
    change::<Fixture>(&mut db, &id, "thread", Close, "proof")?;
    assert_eq!(status(&db, Some(&id), false)?["work"][0]["phase"], "done");
    Ok(())
}
