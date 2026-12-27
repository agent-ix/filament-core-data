# Current consumer source census

Read-only snapshot, 2026-12-27. These exact source/lock observations supersede the older draft census for current pins. They do not establish adoption of the upcoming reconciled rehearsal candidate or supply a new owner approval. Historical Business observation `r24507` remains bound to fbb4bde6 / ced6fc61.

| Required consumer | Current main | Observed dependency boundary | Retained lock SHA-256 |
| --- | --- | --- | --- |
| Contract Codegen | `47652cb2d94bc81a1cbb445f409a3fd033709e54` | Extraction frontend 0.2.2 and IR 0.1.2 at FCD `6a87bfe5bfe3f1f3a483ec8f05bb6f137b4dd7a6`; schema 0.3.1 at `0a4747df98b0a293c34ec81a56e400b3d8209e8c` | Cargo.lock `0a720aee242a78be82c97b18f39f8bf3a1d23a704bedfc25bbd659cc1a5c056f` |
| Quire | `0d7ebfb345e376285e614378f26054357f82ddb1` | Schema 0.3.1 at FCD `0a4747df98b0a293c34ec81a56e400b3d8209e8c` | Cargo.lock `44c6120c63a0b67c8ffacd64ef91eab08ec3f881a2819d941b04b94da620ac9f` |
| Quoin | `71b56ff02f2d618902fcd0949f567652d71aca5f` | Rust schema 0.3.1 at FCD `0a4747df98b0a293c34ec81a56e400b3d8209e8c`; npm semantic-core 0.4.5 and semantic-schema 0.10.0 | rust/Cargo.lock `6897fe21ea058caf46c3882950ede0fb6c4f16a19f0c5c914b83d4ec9ade90c3`; pnpm-lock.yaml `ac39c45c8835ae5246d4a5c589d44e9cd48741031a727170d500c87ff3eaf761` |
| Business Spec Objects | `96cc66b5267f04647a77071ef960079249cb2a49` | Make FCD_REV now `0a4747df98b0a293c34ec81a56e400b3d8209e8c` | Makefile `1a8be6d644c25b78f1a4841b2dfb5bbb4ffd730c53b65f91a83d46c1bfb0ef3b`; package-lock.json `8d119b24924c868cb96939cedd11b4dd698bfdbd25336e55ea715b5f52d29c96`; Cargo.lock `053fed06505ffd1eb9d365c0000093e8d3aeddc89bd09ea2d34262b5a6950e20` |

Fetched exact-main commit IDs, then fetched each file through the repository contents API bound to that full commit. Retained raw files: `/private/tmp/hard25-current-<repository>-<file>` (slash in file path replaced by hyphen). No repository checkout, lock, pin or package was changed by this census.

## Existing migration evidence

PLAT-301 latest comment `97ed890e-78e5-4007-9ea0-e4324c8fe766` records Peter's separately authorized source migration and its actual runs, with no compatibility exceptions accepted. It names FCD #507/#508; Quire #922; Business #90; Contract IR #1391; FSL #6867/#6868; Codegen #1130; Quoin #1506. It describes matched reader/writer/lock rollback, retained v1 bytes and retained v2 data. Live PLAT-301 state is Done, and arch confirmed the gates lane is shut down. Do not rerun those passed migrations or describe PLAT-301 as still waiting for an initial migration decision.

That comment separately keeps public compiler promotion and first-major freeze under PLAT-254. PLAT-254 latest comment `d701a974` binds the prior `ccc23cdb` rehearsal `r44676`, receipt reassessment `r44713`, archive SHA `ea0c26d17c5b7817fda501c09dd30202b83781449138d7a8e2cd2a2588c6e523`, receipt SHA `2c9a3d13b259ae1c67378baedde876152cc1fd413b743afd5cd257cac5ae88f7`. Those are valid historical exact-candidate results, not current merged-source qualification. Catalog target, program evidence and least-privilege publication review remain required.

Final reviewed records must distinguish this current source census, those existing migration dispositions, the bounded old Business local build, and the upcoming exact reconciled candidate. Never relabel one as another.
