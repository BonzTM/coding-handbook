# CODEOWNERS template -> .github/CODEOWNERS
#
# Placement: this file lives at .github/CODEOWNERS (GitHub also accepts repo-root
# or docs/ CODEOWNERS; pick ONE). It auto-requests review from the listed owners
# when matching paths change, and pairs with the repo AGENTS.md Change Routing
# table: routing says which doc to read, CODEOWNERS says who must approve.
# Keep the two in sync — same package areas, same owners.
#
# Rules: last matching pattern wins, so order general -> specific. Owners are
# GitHub @users or @org/teams and must have write access. Replace every <owner>.

# Fallback owner for anything not matched below.
*                       <@org/team-platform>

# Domain rules and the traits they need.
/crates/core/                          <@org/team-domain>

# Assembly, configuration, and shutdown. Pairs with .env.example.
/crates/service/src/lib.rs             <@org/team-platform>
/crates/service/src/config.rs          <@org/team-platform>
/crates/service/src/telemetry.rs       <@org/team-observability>

# Transport adapters.
/crates/service/src/http/              <@org/team-api>
/crates/service/src/grpc/              <@org/team-api>
/crates/service/src/messaging/         <@org/team-api>

# Identity.
/crates/service/src/auth/              <@org/team-security>

# Queries, migrations, and query metadata.
/crates/service/src/db/                <@org/team-data>
/crates/service/migrations/            <@org/team-data>
/.sqlx/                                <@org/team-data>

# Published wire contracts (.proto, OpenAPI). Contract changes need extra scrutiny.
/api/                   <@org/team-api>

# Dependencies, lint policy, and the toolchain.
/Cargo.toml                            <@org/team-platform>
/Cargo.lock                            <@org/team-platform>
/deny.toml                             <@org/team-security>
/clippy.toml                           <@org/team-platform>
/rust-toolchain.toml                   <@org/team-platform>

# Build, CI, release automation.
/.github/               <@org/team-platform>
/Makefile               <@org/team-platform>

# Keep the contributor contract owned so its invariants do not drift.
/AGENTS.md              <@org/team-platform>
/README.md              <@org/team-platform>
