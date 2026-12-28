<a href="../README.md"><img src="media/guide-automation.svg" width="100%" alt="Okhema · Automation"></a>

[Okhema](../README.md)  ·  [Features](../README.md#features)  ·  [Guides](guides.md)  ·  [Automation](automation.md)

# Improve a skill without losing the original

Compare an existing skill with a proposed revision in a local Solo workspace. The owner chooses a trusted, deterministic judge and two to 24 distinct held-out cases. Keep evaluation inputs separate from the material used to write the new skill. Include regression checks that cover other uses of the skill.

```sh
okhema methods compare SKILL CANDIDATE --judge ABSOLUTE_EXECUTABLE --case CASE_A --case CASE_B
```

Use a simple installed skill name. Both the original and candidate are UTF-8 Markdown. Cases are UTF-8 text. Each file may be up to 128 KiB. Supply fixed program arguments with repeated `--arg`. The preview shows the exact command and fingerprints of the workspace, inputs and judge. Verify the program and its dependencies yourself. The program runs with your account’s access and can read private material. Keep cases and results local unless the owner has explicitly approved an external service.

Repeat the same command with `--approve DIGEST` to evaluate. For each input the judge reads one JSON object from standard input with string fields `skill` and `case`. Return only `{"score":80}` on standard output, using an integer from 0 to 100. Run each comparison independently. The 90-second deadline applies to the entire comparison. A score reflects only what your judge measures.

**Automatic adoption is opt-in.** Include `--adopt-if-better` during preview and execution to authorize just that change. Approval covers the precise candidate, cases, judge and operation. Require a strict gain on at least one case and no losses. An unchanged result, failed evaluator, altered input or regression prevents adoption. Keep the target idle throughout. A backup and the scores are recorded under the workspace’s private state before replacement.

Save the rollback receipt. Run `okhema methods rollback SKILL RECEIPT` to restore the original. Rollback refuses to overwrite later edits. Protect the private records and skills in your own backup.

[All guides](guides.md)

---

[Okhema](../README.md)  ·  [Features](../README.md#features)  ·  [Guides](guides.md)  ·  [Automation](automation.md)  ·  [Back to Automate approved routines →](automation.md)
