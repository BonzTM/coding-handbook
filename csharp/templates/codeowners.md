# Destination: .github/CODEOWNERS
# GitHub requests a review from the owners of each changed path. The last matching
# line wins, so the general one comes first. An owner is a user or a team with
# write access. With one maintainer, keep only the first line.

*                                   <@org/team>

# Published contracts affect other teams.
/api/                               <@org/team-api>
/contracts/                         <@org/team-api>

# Permissions, tokens and audit.
/src/<App>.Api/Auth/                <@org/team-security>

# Schema changes can block or lose data.
/src/<App>.Infrastructure/Data/     <@org/team-data>

# The gate, the workflows and the versions.
/.github/                           <@org/team-platform>
/verify.ps1                         <@org/team-platform>
/global.json                        <@org/team-platform>
/Directory.*.props                  <@org/team-platform>
/nuget.config                       <@org/team-platform>
