# Destination: .github/CODEOWNERS. The last matching pattern wins.
# With one maintainer, keep only the first rule.
*                           <@owner>
/src/<app>/core/            <@domain-owner>
/src/<app>/db/              <@data-owner>
/alembic/                   <@data-owner>
/api/                       <@api-owner>
/.github/                   <@platform-owner>
/Dockerfile                 <@platform-owner>
/k8s/                       <@platform-owner>
/uv.lock                    <@platform-owner>
