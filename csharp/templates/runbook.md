<!--
Destination: docs/runbook.md. A new person on call must be able to resolve every
alert with this file alone. Change it together with the deployment, the alerts
and the behavior. Rules: <HANDBOOK_URL>/../platform/process/operability.md
Replace every <PLACEHOLDER>. Delete a section only when it does not apply.
-->

# Runbook: <SERVICE_NAME>

<What this service does, and for whom.>

## Owners

| Role | Who, and how to reach them |
|---|---|
| owner | <PERSON OR TEAM> |
| on call | <ROTATION AND LINK> |
| escalation, in this order | <CONTACTS> |
| environments | <NAMES AND ADDRESSES> |
| dashboards, logs, traces | <LINKS> |

## Objectives

| Indicator | Objective | Budget | When the budget is empty |
|---|---|---|---|
| valid requests without a 5xx | <99.9% in 30 days> | <43 min> | <FREEZE RISKY CHANGES> |
| valid requests under <250 ms> | <99% in 30 days> | <...> | <...> |
| events handled in time | <99% in 7 days> | <...> | <...> |

## Alerts

Every page has a section here.

### <ALERT NAME>

- **Fires when:** <CONDITION AND OBJECTIVE>
- **Users see:** <IMPACT>
- **Look at:** <DASHBOARD OR QUERY>, the last release, and the [dependencies](#dependencies).
- **Do:** <ROLL BACK | TURN OFF THE FLAG | ADD REPLICAS | WAIT FOR THE DEPENDENCY>
- **Escalate when:** <CONDITION AND TIME>

<!-- region broker -->
### Age of the oldest event

- **Fires when:** an event waits longer than <5 MINUTES>.
- **Look at:** `orders.store.outage`, the log records "store unavailable" and "event dead-lettered", and `/readyz`.
- **Do:** In an outage, repair the database. The worker continues alone and loses nothing. Otherwise, one event fails again and again. It becomes a dead letter after about two minutes.

### Dead letters

- **Fires when:** a dead letter waits.
- **Do:** Read `class` and `reason` in the table `dead_letters`. Repair the cause. Then run the image with `--redrive <class>`. Exit code 1 means that a letter stayed. The output names it with `queue` and `fingerprint`.
<!-- endregion -->

## Operations

| Task | Command | Remarks |
|---|---|---|
| deploy | <COMMAND> | Create the migration Job first, and wait until it completes. |
| roll back | <DEPLOY THE PREVIOUS DIGEST> | Expected time: <MINUTES>. A migration does not go back: <WHAT TO DO>. |
| scale | <COMMAND> | From <MIN> to <MAX> replicas. The pool sizes of all replicas together stay below the limit of the database. |
| stop | the platform sends SIGTERM | `/readyz` fails, accepted work finishes, then the process ends. |

### Rollout

| Value | Start |
|---|---|
| steps | one instance, then half, then all |
| observation of each step | 30 minutes |
| final observation | 24 hours, and one run of each scheduled job |
| abort | a burn rate above 14.4 for 5 minutes, or wrong data |

### Incident

| Value | Start |
|---|---|
| major incident | users cannot finish a critical journey, or data is lost or exposed |
| acknowledge a page | 15 minutes |
| next update in a major incident | 30 minutes |
| observation after the recovery | 1 hour |
| review | within 5 working days |

The steps are in <HANDBOOK_URL>/../platform/process/incident-response.md.

## Runtime Deep-Dive Tools

Use them when the dashboards do not explain a problem. The image has no shell. Attach a container that shares the processes of the service and runs as the same user:

```bash
kubectl debug pod/<POD> -it --profile=restricted --target=app --image=<SDK_IMAGE_FROM_DOCKERFILE> -- bash
```

Then, in that container:

```bash
export HOME=/tmp/home && mkdir -p "$HOME"
dotnet tool install dotnet-counters --tool-path /tmp/tools
TMPDIR=/proc/1/root/tmp /tmp/tools/dotnet-counters monitor --process-id 1
```

Without `TMPDIR`, the tools find no process, because the socket is in the `/tmp` of the service. `dotnet-counters` comes first for latency and memory. For a leak, a deadlock or a hang, install `dotnet-dump` in the same way: `collect -p 1`, then `analyze` with `clrstack` and `dumpheap -stat`. A dump contains data of users. Treat it like the database.

## Dependencies

| Dependency | Used for | When it is down | What to do |
|---|---|---|---|
| <DATABASE> | <...> | <`/readyz` FAILS, 503> | <...> |
| <IDENTITY PROVIDER> | signing keys | Known keys work for 24 hours. Then every request gets 503. | <...> |
| <SERVICE> | <...> | <...> | <...> |

## Configuration And Secrets

The README of the project lists every key. A start that fails names the wrong key.

| Secret | Place | Owner | How a new value reaches the process | Last rehearsal |
|---|---|---|---|---|
| <NAME> | <PATH IN THE STORE> | <WHO> | <RESTART OR RELOAD> | <DATE> |

## Recovery

- **It does not start:** Read the first error. It names a missing key, a secret or a port.
- **Wrong or lost data:** Restore from <LOCATION>. The restore loses at most <TIME>. Last tested restore: <DATE>.
- **Everything is down:** Start <DEPENDENCIES IN ORDER>, then this service.
