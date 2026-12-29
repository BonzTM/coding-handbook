# Installed as .github/CODEOWNERS. The last pattern that matches wins.
# An owner is a user or team with write access. A project with one maintainer
# needs only the first line, and it must not require a review from code owners.

*                   <owner>

# Changes that another team or service can see.
/api/               <owner>
/crates/service/migrations/ <owner>
/crates/service/src/auth/ <owner>

# The policy that every change must pass.
/deny.toml          <owner>
/clippy.toml        <owner>
/rust-toolchain.toml <owner>
/.github/           <owner>
