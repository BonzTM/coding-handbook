# Configuration

How a program reads its settings once and refuses to start with a bad one. The [names](../../platform/operations.md#configuration-names) of shared settings are the same in every language.

## Default Approach

Read configuration in the `config` module, with `clap`. Every setting is a flag that also reads an environment variable. Precedence is flag, then variable, then default.

```rust
/// Time allowed to produce a response.
#[arg(long, env = "HTTP_REQUEST_TIMEOUT", default_value = "10s", value_parser = duration)]
request_timeout: Duration,
```

One attribute gives the name, default, parser, error message, and `--help` text. You need no other configuration library.

### Parse Into A Type That Cannot Be Wrong

Convert the raw arguments once into a validated `Config`. [`config/mod.rs`](../reference/exampleservice/crates/service/src/config/mod.rs) shows both halves.

- Use types that reject bad values: `IpAddr`, `NonZeroU32`, `Url`, `PathBuf`, and enums with `ValueEnum`.
- Write durations with a unit, such as `15s`. A bare `15` is rejected.
- Model settings that belong together as an enum. `AuthConfig::Tokens` holds an issuer, an audience, and the source of the keys, so the code never sees half of them.
- Check settings that depend on each other in one place. The inner limit must be the shorter one: lock before statement, pool wait before request, request before shutdown grace. The error names the variable to set.
- Load only what a command needs. `migrate` works without identity settings.

### Safe By Default

The default is the safe choice. `APP_ENV` is `production` when it is missing, and only `development` and `test` accept an unsafe value.

| Setting | Default | Unsafe value |
|---|---|---|
| identity | verify tokens | `AUTH_ENABLED=false` |
| storage | PostgreSQL | `STORAGE=memory` |
| database TLS | `sslmode=verify-full` | any other mode |
| broker TLS | `tls://` | any other scheme |
| gRPC transport | mutual TLS | `TLS_MODE=plaintext`. It warns in every environment, because a mesh can encrypt. |
| gRPC reflection | off | `GRPC_REFLECTION=true` |

A service without configuration refuses to run. It must not run open.

### Secrets

- A secret has no flag, because the process list shows arguments. [`config/secrets.rs`](../reference/exampleservice/crates/service/src/config/secrets.rs) reads the variable, and `--help` names it.
- Wrap it in `secrecy::SecretString`. `Debug` prints it as redacted, and dropping it clears the memory.
- Refuse an address that contains a password, such as `NATS_URL`. An address appears in logs and errors.
- An empty secret counts as missing. An empty variable is a common deployment mistake.
- Discard the error of a parser that can quote the secret, such as the one for a database URL.
- Check whether a parsed type hides the secret too. The `Debug` output of `PgConnectOptions` contains the password.
- Call `expose_secret()` only where the value is used.

### Feature Flags

Use a typed setting. A change means a restart, which suits most rollouts.

If a value must change at run time, keep a snapshot in `tokio::sync::watch`. Validate the new one first, and keep the old one when it is invalid.

Record who removes a flag and when. Delete the losing branch with it. A flag service is an external dependency and needs a decision record.

### Documentation

`--help` is the authoritative list. Commit `.env.example` with the same keys, safe values, and one comment line each. Never commit `.env`. The program does not read the file. Load it with `set -a; . ./.env; set +a`. A test runs `check-config` with the example file, so a copy of it starts. Compare the lists:

```bash
diff <(cargo run -q -- --help | grep -oE '\[env: [A-Z_]+' | sed 's/.*: //' | sort -u) \
     <(grep -oE '^(# )?[A-Z][A-Z_]+=' .env.example | tr -d '# =' | sort -u)
```

### Clap Details

- An argument id is the field name and must be unique across flattened groups. Set `id = "..."` or `long = "..."` when two groups share a name. Otherwise a debug build panics at startup.
- `required_if_eq` ignores default values. Check conditional requirements in your own code.
- When a type has both `From<String>` and `FromStr`, clap uses `From`. For `EnvFilter`, that drops directives it cannot read. Name the strict one: `value_parser = EnvFilter::from_str`.

## Common Mistakes And Forbidden Patterns

- `std::env::var` outside the `config` module. A lint rejects it in `core`.
- A malformed value that silently becomes the default.
- `Option<String>` passed deep into the program and checked at first use.
- Settings in a `static` or `LazyLock`.
- `std::env::set_var` in a test. It is `unsafe` in the 2024 edition, because it races with other threads. `Cli::parse_flags` ignores the environment. For everything else, start a child process.

## Verification And Proof

- Unit tests cover each parser at its limits, and each unsafe value without `APP_ENV`.
- [`cli.rs`](../reference/exampleservice/crates/service/tests/it/cli.rs) proves that defaults refuse to start, flags override variables, and no secret appears in output.
- `<binary> check-config` validates a deployment without serving.

Add a key with [add-config-key.md](../recipes/add-config-key.md).
