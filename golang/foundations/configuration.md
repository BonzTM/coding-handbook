# Configuration

How a process reads its settings and refuses bad ones.

## Default Approach

- Read every setting from environment variables, once, in `internal/config`. The shared names are in the [operations contract](../../platform/operations.md#configuration-names).
- Command-line flags select a mode of a service. They do not carry settings. One source needs no order of precedence, a manifest sets variables anyway, and other users of the machine can read a flag in the process list. See [ADR 0005](../decisions/0005-service-settings-from-the-environment.md). In a CLI, flags carry the input of the user.
- Return a typed `Config` that is valid, or an error that names every bad key. One failed start then shows all problems.
- Validate before you open a listener or a connection.
- An error names the key and the expected form. It never prints the value, because the value can be a secret in the wrong place.
- Pass each component only the part that it needs. No other package reads the environment.

The [reference loader](../reference/exampleservice/internal/config/config.go) shows all of this without a library.

### Secure Defaults

- An absent `APP_ENV` means `production`. Only `development` and `test` relax a rule.
- A setting that is unsafe in production stops the start there. A warning is not sufficient. See [secure start](../../platform/security.md#secure-start).
- The default of each optional key is a value that you would run in production.

### Documentation

`.env.example` lists every key with its default, its unit and one comment. It is the only list. The README links to it. Values in it are safe to commit.

### Feature Flags

- The default is a boolean in `Config` and a restart.
- When a switch must change without a restart, replace an immutable snapshot. Validate the new one first, and keep the old one if it is not valid. Replace the whole snapshot. A reader otherwise sees one new and one old flag in the same request.

  ```go
  type Flags struct{ current atomic.Pointer[flagValues] }

  func (f *Flags) NewCheckout() bool { return f.current.Load().newCheckout }

  func (f *Flags) Replace(next flagValues) error {
  	if err := next.validate(); err != nil {
  		return err
  	}
  	f.current.Store(&next)
  	return nil
  }
  ```

- Use a flag service only for targeting or percentage rollouts. Give it a static fallback.
- Delete the flag and its dead branch after the rollout. Create that task when you create the flag.

## Common Mistakes And Forbidden Patterns

- `os.Getenv` outside `internal/config`.
- A default that replaces a value which does not parse.
- Settings in `init` or in package variables.
- A secret as a command-line flag. Every user of the machine can see it in the process list.

## Verification And Proof

- Tests cover a valid production configuration, each required key, each refused combination and one value that does not parse.
- A test proves that an error does not contain the value.
- Start the binary without settings. It must exit with an error that names every required key.
