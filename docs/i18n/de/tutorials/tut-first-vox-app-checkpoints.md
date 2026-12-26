---
title: "Tutorial: erste .vox-App (Checkpoints)"
description: "Prüfpunkte für einen minimalen Kompilier-/Ausführungspfad"
category: "Tutorials"
status: "current"
sort_order: 3
schema_type: "HowTo"
---

# Erste `.vox`-App — Checkpoints

Verwenden Sie diese Checkliste parallel zu [Erstellen einer kollaborativen Aufgabenliste](tut-first-app.md) und den [Golden-Beispielen](../../../examples/golden/hello.vox).

## Checkpoint A — Parsen

- [ ] `app.vox` mit einer `fn` auf oberster Ebene erstellen oder `examples/golden/hello.vox` verwenden.
- [ ] `vox check app.vox` endet mit **0** (oder Parse-Diagnosen beheben).

## Checkpoint B — Typprüfung + HIR

- [ ] `vox check app.vox` zeigt keine Typfehler an.
- [ ] Optionales JSON: `vox check app.vox --json` und bestätigen, dass Diagnosen `error_code` und `severity` enthalten, wenn sie aus der gemeinsamen Pipeline ausgegeben werden.

## Checkpoint C — Erstellen / Ausführen (falls zutreffend)

- [ ] `vox build app.vox` oder der dokumentierte Build-Einstiegspunkt Ihres Projekts.
- [ ] `vox run …` für den Skriptmodus (siehe [CLI-Referenz](../reference/cli.md)).

## Checkpoint D — mens (optional)

- [ ] Mit dem Feature **`populi`**: lokaler Smoke-Test für `vox populi serve` (setzt voraus, dass `vox-ml-cli` mit dem Feature `populi` installiert ist; siehe [Über die CLI hinaus](../reference/installation.md#beyond-the-cli) und [Populi SSOT](../reference/populi.md)).

Wenn Sie nicht weiterkommen, erfassen Sie die **vollständige** Diagnoseausgabe und gleichen Sie sie mit dem [Parser-Inventar](../reference/parser-ambiguity-inventory.md) und der [CLI-Referenz](../reference/cli.md) ab.


