# Copyright (C) 2026 Micah Robertson
# SPDX-License-Identifier: MIT
# /// script
# requires-python = ">=3.11"
# dependencies = ["standardwebhooks==1.4.2"]
# ///
"""Test real deliveries to two loopback-only contract fixtures.

Run uv run scripts/test-webhooks.py <path-to-okhema>. These small receivers
cover the signed event paths, not the vendor runtimes or their hosted relays.
"""

from base64 import b64decode, b64encode
from contextlib import contextmanager
from datetime import datetime, timedelta, timezone
import hmac
from http.server import BaseHTTPRequestHandler, HTTPServer
import json
from pathlib import Path
import secrets
import subprocess
import sys
import tempfile
from threading import Thread
import time

from standardwebhooks.webhooks import Webhook, WebhookVerificationError


EXE = Path(sys.argv[1]).resolve(strict=True)
KIND = "run.settled"
SCOPE = "Projects/one"
ROUTES = {"routine": "/routine", "gateway": "/p/demo/webhooks/check"}


def verify_routine(secret, headers, body):
    # OpenBot v0.98.1 docs/webhooks.md, Standard Webhooks sender. Validate
    # against a separate implementation of the standard, not the Okhema signer.
    return Webhook(secret).verify(body, headers)


def verify_gateway(secret, headers, body):
    # Compatibility subset of Hermes v1.1.2 generic signature routing. The
    # message identifier and timestamp must both be covered by the signature.
    timestamp = headers["webhook-timestamp"]
    if abs(int(timestamp) - time.time()) > 300:
        raise ValueError("stale delivery")
    key = b64decode(secret.removeprefix("whsec_"), validate=True)
    signed = f"{headers['webhook-id']}.{timestamp}.".encode("ascii") + body
    mac = hmac.digest(key, signed, "sha256")
    expected = "v1," + b64encode(mac).decode("ascii")
    if not any(hmac.compare_digest(expected, item)
               for item in headers["webhook-signature"].split()):
        raise ValueError("invalid signature")
    return json.loads(body)


def routine(event, *, kind=KIND, revision=1, paused=False):
    # Standard Webhooks maps the entire object to routine data. The test
    # filter is /data/revision, evaluated from the root of the signed body.
    datetime.fromisoformat(event["timestamp"])
    if paused or event["type"] != kind or event["data"]["revision"] != revision:
        return "ignored"
    return "start"


def gateway(event, path, *, profile="demo", route="check", kinds=(KIND,)):
    if path != f"/p/{profile}/webhooks/{route}":
        return "unavailable"
    # No GitHub or GitLab event headers in an Okhema delivery.
    kind = event.get("event_type") or event.get("type")
    return "start" if not kinds or kind in kinds else "ignored"


@contextmanager
def listener(name, secret, verify):
    receipts = {}
    deliveries = []

    class Receiver(BaseHTTPRequestHandler):
        def log_message(self, *_):
            pass

        def do_POST(self):
            headers = {k.lower(): v for k, v in self.headers.items()}
            if self.path != ROUTES[name] or headers.get("content-type") != "application/json":
                self.send_error(404)
                return
            length = int(headers.get("content-length", 0))
            if not 0 < length <= 4096:
                self.send_error(400)
                return
            body = self.rfile.read(length)
            event = verify(secret, headers, body)
            deliveries.append((headers, body, event))
            receipt = (self.path, headers["webhook-id"])
            if receipt in receipts:
                status = 200
            else:
                outcome = routine(event) if name == "routine" else gateway(event, self.path)
                receipts[receipt] = outcome
                status = 202
            self.send_response(status)
            self.send_header("Content-Length", "0")
            self.end_headers()

    with HTTPServer(("127.0.0.1", 0), Receiver) as server:
        thread = Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            yield f"http://127.0.0.1:{server.server_port}{ROUTES[name]}", receipts, deliveries
        finally:
            server.shutdown()
            thread.join(timeout=5)


def exercise_signatures(verify, secret, headers, body):
    # An old but correctly signed request must fail for freshness alone.
    old = datetime.now(timezone.utc) - timedelta(hours=1)
    stale = dict(headers)
    stale["webhook-timestamp"] = str(int(old.timestamp()))
    stale["webhook-signature"] = Webhook(secret).sign(headers["webhook-id"], old, body)
    for meta, payload in [
        (headers, body + b" "),
        ({**headers, "webhook-id": "changed"}, body),
        ({**headers, "webhook-signature": "v1,AAAA"}, body),
        (stale, body),
    ]:
        try:
            verify(secret, meta, payload)
        except (ValueError, WebhookVerificationError):
            continue
        raise AssertionError("invalid or stale event accepted")


def run(work, *args, data=None):
    result = subprocess.run([EXE, *args], input=data, encoding="utf-8", cwd=work,
                            timeout=30, capture_output=True, check=True)
    return result.stdout


def exercise(name, verify):
    secret = "whsec_" + b64encode(secrets.token_bytes(32)).decode("ascii")
    with tempfile.TemporaryDirectory(prefix="receiver ") as folder:
        root = Path(folder)
        run(root, "init", "work", "--apply")
        work = root / "work"
        (work / SCOPE).mkdir(parents=True, exist_ok=True)
        key = root / "signing"
        key.touch(mode=0o600)
        key.write_text(secret, encoding="ascii")
        with listener(name, secret, verify) as (url, receipts, deliveries):
            add = ("client", "add", name, "--scope", SCOPE, "--capability", "events_since",
                   "--event-type", KIND, "--secret-file", root / "reader",
                   "--capability", "delivery", "--destination", url,
                   "--loopback", "--webhook-key", key)
            digest = json.loads(run(work, *add))["preview_digest"]
            run(work, *add, "--apply", digest)
            run(work, "events", "enroll", "worker", "--scope", SCOPE, "--kind", KIND,
                "--source", "local")
            fixture = json.dumps({"id": "first", "subject": "private-subject",
                                  "revision": 1, "type": KIND})
            for _ in range(2):
                run(work, "events", "publish", "worker", data=fixture)
                run(work, "events", "pump", "--once")
            assert list(receipts.values()) == ["start"]
            (headers, body, event), = deliveries
            assert event["id"] == headers["webhook-id"]
            assert set(event) == {"id", "type", "v", "timestamp", "data"}
            assert event["v"] == 1 and event["type"] == KIND
            assert set(event["data"]) == {"subject", "revision"}
            assert event["data"]["revision"] == 1
            assert b"private-subject" not in body and b"Projects/one" not in body
            status = json.loads(run(work, "client", "test", name))
            assert status["events"]["accepted"] == 1
            exercise_signatures(verify, secret, headers, body)
            if name == "routine":
                assert routine(event, paused=True) == "ignored"
                assert routine(event, kind="run.failed") == "ignored"
                assert routine(event, revision=2) == "ignored"
            else:
                assert gateway(event, ROUTES[name], profile="other") == "unavailable"
                assert gateway(event, ROUTES[name], route="other") == "unavailable"
                assert gateway(event, ROUTES[name], kinds=("run.failed",)) == "ignored"
            print(f"Passed {name} local signature, negative vectors, filters and receipt.")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Run with assertions enabled")
    exercise("routine", verify_routine)
    exercise("gateway", verify_gateway)
