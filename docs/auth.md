# Optional Social Authentication (`bs auth`)

Beast Search operates **zero-key by default**. The `bs auth` command family is an optional, fail-closed interface for managing read-only credentials on login-gated non-YouTube social platforms.

> **Warning:** Optional read-only social authentication is unofficial and may violate platform Terms of Service, trigger rate limits, or result in account suspension. Use **only** a dedicated burner account, never your primary account. Beast Search never logs or displays raw credentials.

## Supported Platforms & Custom Sources

`bs auth` supports optional read-only social platform slugs and scoped BYO custom source identifiers:

- `x`
- `instagram`
- `linkedin`
- `facebook`
- `tiktok`
- `source:<id>` (scoped credential for a BYO custom source defined in `custom.toml`, where `<id>` matches `[a-z0-9][a-z0-9_-]{0,63}`)

## Commands

### Inspect status

```bash
bs auth status
bs auth status x --json
```

Displays whether a platform is configured, its `storage_mode`, and a truncated domain-separated `account_hash` (16 lowercase hex characters). Raw secrets are never printed.

### Store a credential

Credentials are accepted **only** via `--stdin` or `--from-env <ENV_VAR>` (never as raw CLI arguments) and are capped at **64 KiB**. Explicit `--accept-tos` acknowledgement is mandatory.

```bash
# Via stdin (recommended so secrets stay out of shell history)
printf '%s' "$MY_BURNER_COOKIE" | bs auth set x --stdin --accept-tos

# Via environment variable
bs auth set linkedin --from-env LINKEDIN_BURNER_TOKEN --accept-tos --json

# For a BYO custom source in custom.toml
bs auth set source:my-api --from-env MY_API_TOKEN --accept-tos --json
```

### Verify integrity

```bash
bs auth verify x
bs auth verify x --json
```

Checks the stored metadata record and verifies integrity and `account_hash` without revealing the secret.

### Remove and wipe

```bash
bs auth remove x
bs auth remove x --json
```

Deletes metadata, removes keyring entries (when a keyring backend is active), and performs a best-effort zero-overwrite before removing any local plaintext credential file (up to 1 MiB).

## Security & Storage Model

- **Fail-closed keyring handling:** Without an active OS keyring backend, `bs auth set` refuses to store credentials and returns `KEYRING_UNAVAILABLE` (exit code `2`) rather than silently falling back to disk.
- **Explicit encrypted file fallback (`auth.enc`):** When no OS keyring backend is available, pass `--allow-plaintext-auth-file` alongside `--accept-tos` to store credentials in a local `chacha20poly1305` encrypted `auth.enc` file with CSPRNG keys and nonces:

  ```bash
  printf '%s' "$MY_BURNER_COOKIE" | bs auth set x --stdin --accept-tos --allow-plaintext-auth-file
  ```

  Permissions are restricted to the current user (best-effort POSIX `0600` or Windows `icacls` current-user SID ACL). A loud warning is printed on both `set` and `status` so fallback storage is never silent.
- **In-memory hygiene:** Credentials are wrapped in `SecretString`, which redacts `Debug`/`Display` as `[REDACTED]`, omits `serde::Serialize`, and overwrites memory with zeros on drop.
- **Structured errors:** With `--json`, failures emit a nested error envelope with `code`, `message`, `hint`, `retryable: false`, and exit code `1` or `2`.

| Error Code | Exit Code | Cause |
| --- | --- | --- |
| `KEYRING_UNAVAILABLE` | `2` | No OS keyring backend available and `--allow-plaintext-auth-file` was not passed. |
| `TOS_NOT_ACCEPTED` | `2` | Missing `--accept-tos` acknowledgement. |
| `UNSUPPORTED_PLATFORM` | `2` | Target is not one of `x`, `instagram`, `linkedin`, `facebook`, `tiktok`, or a valid `source:<id>`. |
| `EMPTY_CREDENTIAL` | `2` | Provided credential was empty or whitespace-only. |
| `CREDENTIAL_TOO_LARGE` | `2` | Payload exceeded 64 KiB. |
| `INVALID_ARGS` | `2` | Neither or both of `--stdin` / `--from-env` were supplied, or env var is unset. |
| `AUTH_NOT_CONFIGURED` | `1` | No credential record exists for the requested platform. |
| `AUTH_VERIFICATION_FAILED` | `1` | Integrity or account-hash verification failed. |

## Related Documentation

- [Safety & Security](safety.md)
- [Configuration](config.md)
- [Social Platforms: X](x.md) · [Instagram](insta.md) · [LinkedIn](linkedin.md) · [Facebook](facebook.md) · [TikTok](tiktok.md)
