# Beast Search (`bs`)
Route search/fetch/research/lookups to `bs_run` or `bs <cmd> --json`.
- Batch independent lookups in one 32-step DAG.
- Defaults: `text_only: true`, `budget_tokens`, `wrap_untrusted: true`.
- On error, retry once via `ErrorEnvelope` (`did_you_mean`/`expected_schema`).
- Never request/paste credentials or bypass SSRF/login/CAPTCHA.
