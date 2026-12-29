# Configuration

Configuration rules for programs that fail at startup instead of failing in use.

## Default Approach

Read configuration once, in `config.rs`, with `clap`. Every setting is a command line flag that also reads an environment variable. Precedence is flag, then environment variable, then default.

```rust
/// Time allowed to produce a response.
#[arg(long, env = "HTTP_REQUEST_TIMEOUT", default_value = "10s", value_parser = duration)]
request_timeout: Duration,
```

One attribute gives you the name, default, parser, error message, and `--help` text. You need no separate configuration library.

### Parse Into A Type That Cannot Be Wrong

Convert the raw arguments once into a validated `Config`. [`config.rs`](../reference/exampleservice/crates/service/src/config.rs) shows both halves.

- Use types that reject bad values: `SocketAddr`, `NonZeroU32`, `Url`, `PathBuf`, and enums with `ValueEnum`.
- Write durations with a unit, such as `15s`. A bare `15` is rejected.
- Model settings that belong together as an enum. `AuthConfig::Jwks` holds an issuer, audience, and URL. The code cannot see a half-configured state.
- Validate relationships in `TryFrom`. The error names the variable the operator must set.
- Load only what a command needs. `migrate` works without identity settings.

### Safe By Default

The default must be the safe choice. An unsafe mode needs an explicit value and logs a warning at startup.

| Setting | Default | Explicit opt-out |
|---|---|---|
| identity | verify tokens | `AUTH_MODE=local-dev` |
| storage | PostgreSQL | `STORAGE=memory` |
| gRPC transport | mutual TLS | `TLS_MODE=plaintext` |
| gRPC reflection | off | `GRPC_REFLECTION=true` |

A service started with no configuration must refuse to run. It must not run open.

### Secrets

- Wrap each secret in `secrecy::SecretString`. Its `Debug` output is redacted and its memory is cleared on drop.
- Set `hide_env_values = true`. Without it, `--help` prints the current value.
- Pass secrets as environment variables or mounted files. A command line argument is visible in the process list.
- Discard a parser's error when it can quote the secret. A database URL is the usual case.
- Check whether a parsed type hides the secret too. The `Debug` output of `PgConnectOptions` contains the password.
- Treat an empty secret as missing. An empty variable is a common deployment mistake.
- Call `expose_secret()` at the single point of use.

### Feature Flags

Use a typed boolean or enum setting. Changing it means a restart, and that is acceptable for most rollouts.

If a value must change at run time, keep an immutable snapshot in `tokio::sync::watch` or `RwLock<Arc<Flags>>`. Validate the new snapshot before you replace the old one. Keep the old one when validation fails.

Every flag is temporary. Record who removes it and when. Delete the losing branch with the flag. A flag service is an external dependency and needs a decision record.

### Documentation

- Commit `.env.example` with every key, a safe value, and one comment line.
- `--help` is the authoritative list. Keep `.env.example` equal to it.
- Never commit `.env`. The template `.gitignore` excludes it.

Compare the two lists with:

```bash
diff <(cargo run -q -- --help | grep -oE '\[env: [A-Z_]+' | sed 's/.*: //' | sort -u) \
     <(grep -oE '^(# )?[A-Z][A-Z_]+=' .env.example | tr -d '# =' | sort -u)
```

### Clap Details

- Argument ids default to the field name and must be unique across flattened groups. When two groups both have `max_connections`, set `id = "..."` on one. A debug build panics at startup if you forget.
- `required_if_eq` ignores default values. Check conditional requirements in `TryFrom`.
- Clap quotes a value that its parser rejects. Validate a secret in `TryFrom`, where you write the message.
- When a type has both `From<String>` and `FromStr`, clap uses `From`. For `EnvFilter`, that conversion drops directives it cannot read. Name the strict one: `value_parser = EnvFilter::from_str`.

## Common Mistakes And Forbidden Patterns

- `std::env::var` outside `config.rs`. `core` rejects it by lint.
- A default that disables a security control.
- A malformed value that silently becomes the default.
- `Option<String>` passed deep into the program and checked at first use.
- Settings in a `static` or `LazyLock`.
- `std::env::set_var` in a test. It is `unsafe` in the 2024 edition because it races with other threads. Pass flags to the parser or start a child process.

## Verification And Proof

- Unit tests cover each custom parser at its limits.
- Process tests in [`cli.rs`](../reference/exampleservice/crates/service/tests/it/cli.rs) prove that defaults refuse to start, flags override the environment, and secrets never appear in output.
- `<binary> check-config` validates a deployment's settings without serving.

## Where To Go Next

- Adding a key: [../recipes/add-config-key.md](../recipes/add-config-key.md)
- Secret sources and rotation: [../operations/security.md](../operations/security.md#secrets)
