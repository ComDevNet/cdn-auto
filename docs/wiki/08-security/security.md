---
title: Security
description: Security posture of cdn-auto on a Raspberry Pi edge device - trust boundaries, secrets and where they live, privileges, data protection, destructive-operation guardrails, supply-chain risks, and a hardening checklist.
outline: deep
---

# Security

cdn-auto is a root-installed collection of bash and Python scripts that run unattended on field Raspberry Pis, read local application data, and push it to Amazon S3. There is no network listener in this repository. The security story is therefore about **secrets at rest on a device people can physically touch**, **what the scripts are allowed to do as root or `pi`**, **what leaves the device**, and **how the install is sourced**.

> [!NOTE]
> This page is a code-reading review, not a penetration test. Items are tagged **Observed** (read directly in code), or **Inferred** (a consequence of the code that was not exercised on hardware).

## Trust boundaries

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#1e293b','primaryTextColor':'#e2e8f0','primaryBorderColor':'#475569','lineColor':'#94a3b8','secondaryColor':'#0f172a','tertiaryColor':'#111827','background':'#0b1020','edgeLabelBackground':'#0b1020'}}}%%
flowchart LR
  subgraph PI["Raspberry Pi (physically accessible)"]
    direction TB
    LOGS["RACHEL / OC4D / ModuleGaze logs"]
    DBC[("oc4d_db Postgres<br/>docker, :3000 :3002 local")]
    CFG["config/automation.conf (600)<br/>~/.aws credentials<br/>optional api-credentials / database.url"]
    CDN["cdn-auto scripts<br/>(systemd, user pi)"]
    BAK["/var/backups/oc4d/database (700)<br/>/home/pi/cdn-auto-backups"]
  end
  S3[("Amazon S3<br/>S3_BUCKET, OC4D_BUCKET")]
  ZT["ZeroTier (installed by install.sh)"]
  GH["raw.githubusercontent.com<br/>install.zerotier.com"]
  LOGS --> CDN
  DBC --> CDN
  CFG --> CDN
  CDN -->|"HTTPS, aws cli"| S3
  CDN --> BAK
  GH -.->|"curl, wget at install"| PI
  ZT -.-> PI
  style PI fill:#0f172a,stroke:#334155,color:#e2e8f0
  style S3 fill:#052e1c,stroke:#16a34a,color:#bbf7d0
  style GH fill:#3b1d1d,stroke:#dc2626,color:#fecaca
  style CFG fill:#3b2f0b,stroke:#a16207,color:#fde68a
```

Inbound: nothing in cdn-auto opens a port. Outbound: S3 over HTTPS through the AWS CLI, plus loopback calls to OC4D (`127.0.0.1:3000`) and ModuleGaze (`127.0.0.1:3002`) ([config/README.md:32-35](https://github.com/ComDevNet/cdn-auto/blob/main/config/README.md#L32)). Anything that can read the Pi's disk, or run as `pi`, is inside the boundary.

## Secrets inventory

| Secret | Where it lives | Protection in code | Source |
|--------|----------------|--------------------|--------|
| AWS access keys | `~pi/.aws/` via `aws configure` | Owned by AWS CLI defaults; install offers `aws configure` if absent; the safeguards installer backs up `~/.aws/config` with `umask 077` | [install.sh:30-47](https://github.com/ComDevNet/cdn-auto/blob/main/install.sh#L30), [install-safeguards.sh:11-13](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install-safeguards.sh#L11) |
| Bucket names, org prefix, optional tokens (`OC4D_API_TOKEN`, `OC4D_CLOUD_API_TOKEN`) | `config/automation.conf` | Written with `umask 077`, `chown` to the service user, `chmod 600`; gitignored | [configure.sh:437,472-474](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L437), [.gitignore:2](https://github.com/ComDevNet/cdn-auto/blob/main/.gitignore#L2) |
| OC4D API login (`OC4D_API_IDENTIFIER` / `OC4D_API_PASSWORD`) | Optional file named by `OC4D_API_CREDENTIALS_FILE`, or environment | Example says `chmod 600`; **nothing enforces it** | [api-credentials.example:1-4](https://github.com/ComDevNet/cdn-auto/blob/main/config/oc4d/api-credentials.example#L1) |
| Postgres URL | `OC4D_DATABASE_URL`, `config/oc4d/database.url`, `.database.url`, or the `oc4d-server` env files | None added by cdn-auto | [config/README.md:9,59-60](https://github.com/ComDevNet/cdn-auto/blob/main/config/README.md#L9) |
| DB backups | `/var/backups/oc4d/database/*.sql.gz` | Directory `700`, files `600` | [permissions.sh:4-13](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/lib/permissions.sh#L4), [backup.sh:34](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/backup.sh#L34) |
| Hotspot Wi-Fi passphrase | `hostapd.conf` | The menu **prints it in clear text** and takes new values via `read` echoed to the terminal | [wifi-password.sh:17-28](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/system/wifi-password.sh#L17) |

### Finding S-1: two secret-bearing paths are not gitignored (Observed)

`config/oc4d/database.url`, `.database.url`, and `api-credentials` are listed in `.gitignore` (added after this finding). Keep live copies `chmod 600` on devices; examples remain tracked.

### Finding S-2: credentials passed on command lines (Observed)

When an API token is needed, the shell helper POSTs the password inside a `curl -d` argument ([oc4d_assessment_helpers.sh:384-386](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L384)), which is visible to other local users via `ps` for the call's duration. The Python path sends it in the request body instead ([assessment.py:974-980](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L974)). Both default the identifier to `admin@comdevnet.com` ([oc4d_assessment_helpers.sh:356](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L356), [assessment.py:949](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L949)). The preferred DB-first path needs no password at all ([configure.sh:305](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L305)), and enabling assessments in configure clears `OC4D_API_TOKEN` ([configure.sh:299-301](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L299)).

## Privilege model

| Component | Runs as | Notes |
|-----------|---------|-------|
| Harvester and dispatcher services | `User=$SERVICE_USER` (normally `pi`), `Nice=10`, `CPUQuota=50%`, `MemoryMax` 768M / 384M | Not root ([install.sh:168-226](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install.sh#L168)) |
| Verified-cleanup service | `User=pi`, `CPUQuota=20%`, `MemoryMax=256M`, idle I/O | [install-safeguards.sh:21-39](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/install-safeguards.sh#L21) |
| Installers, configure, repair, recover, DB scripts | root, via `sudo` | Unit files and wrappers are written to `/etc/systemd/system` and `/usr/local/bin` |
| Assessment DB access | `psql` if a URL resolves, else **`sudo docker exec`** into `oc4d_db` | Relies on passwordless sudo for `docker` ([assessment.py:1080-1100](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L1080)) |

Observed hardening is resource-oriented (CPU, memory, I/O, OOM priority). No unit sets `NoNewPrivileges`, `ProtectSystem` or `PrivateTmp`; a grep of the installers finds none of these directives.

### Finding S-3: the config file is executed (Inferred)

The runner loads settings with `source "$CONFIG_FILE"` ([runner.sh:22-28](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L22)), and `configure.sh` writes user-supplied values inside double quotes with no escaping ([configure.sh:439-471](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L439)). Anyone who can write `automation.conf` can run code as `pi` on the next tick. A value containing `$(...)` or a backtick typed into a configure prompt would be evaluated at load time. The file is `600` and owned by the service user, so this is a local-privilege and operator-input concern, not a remote one. When the file is unreadable by the caller, the runner falls back to `sudo cat` into `/tmp/cdn_auto_conf.$$.sh` (mode 600, removed right after) and sources that ([runner.sh:29-39](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L29)). The same `source` pattern applies to the optional credentials file ([oc4d_assessment_helpers.sh:366-369](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/oc4d_assessment_helpers.sh#L366)).

Mitigations in place: `DEVICE_LOCATION` must match `^[A-Za-z0-9_-]{2,64}$` ([configure.sh:86](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L86)); S3 subfolders are slash-trimmed ([configure.sh:85](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L85)). Other prompts (bucket, org, URLs) are not pattern-checked in the lines read.

### Finding S-4: runner rewrites every script on each run (Observed)

Every runner start executes `find scripts -name '*.sh' -exec sed -i 's/\r$//'` to strip CRLF ([runner.sh:12-13](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L12)). It is a convenience for Windows-edited files, but it means the running service user needs write access to the code tree and silently modifies tracked files. A `.gitattributes` (`*.sh text eol=lf`) already normalizes line endings in git.

## Data protection

| Concern | Behavior |
|---------|----------|
| In transit | The AWS CLI uses HTTPS. The dispatcher also probes DNS and HTTPS to S3 before uploading ([runner.sh:110-116](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/runner.sh#L110)) |
| At rest in S3 | cdn-auto does **not** set an encryption flag on normal uploads. Configure's connectivity test first writes plainly, and **retries with `--server-side-encryption AES256`** when that fails, which handles buckets whose policy demands SSE ([configure.sh:495-513](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L495)). Modern S3 encrypts new objects by default, so confirm bucket settings rather than relying on this code |
| At rest on the Pi | Queue CSVs inherit default permissions. Several scripts set `umask 077` ([background-cleanup.sh:3](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/background-cleanup.sh#L3)). There is no disk encryption in this repo |
| Content sensitivity | **Inferred:** RACHEL/ModuleGaze rows include client IPs and user-agents ([test_processor_logging.py:25-26](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/test_processor_logging.py#L25) shows the log shape); assessment uploads are per-student results keyed by student ID. Treat both as personal data under your privacy policy |
| Local retention | Completed queue items are **kept** locally until the S3-verified cleanup proves a byte-identical cloud copy ([s3_helpers.sh:208-212](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L208)) |
| Backups | Mode 600 files in a 700 directory; not encrypted; not copied off the Pi ([Database backup](../06-operations/database-backup.md)) |

## Least-privilege S3 policy (derived)

The code calls these S3 operations. This list is derived from the commands, not from a shipped policy document:

| Operation | Used by |
|-----------|---------|
| `s3 cp` / PutObject | Dispatcher uploads, configure test, assessment uploads ([resilience_helpers.sh:84-93](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/resilience_helpers.sh#L84)) |
| HeadObject, GetObject (with `IfMatch`, optional VersionId) | S3-verified cleanup ([verify_s3_cleanup.py:94-107](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py#L94)) |
| ListBucket (`s3 ls`, `list-objects-v2`) | Backfill, configure bucket/prefix picker, student-prefix sync ([backfill_s3_days.sh:231](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/backfill_s3_days.sh#L231), [assessment.py:306-324](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/process/processors/assessment.py#L306)) |
| GetBucketLocation | Region auto-detection ([s3_helpers.sh:29](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L29)) |
| GetObject on a student-map S3 URI | Optional `OC4D_CLOUD_STUDENT_MAP_S3_URI` |
| No DeleteObject | Cleanup deletes only **local** files |

A scoped IAM user should therefore be limited to the two buckets and prefixes, with no delete or bucket-admin rights. Verified cleanup needs read access to keys the device itself wrote.

## Destructive operations and guardrails

| Operation | Guardrail | Source |
|-----------|-----------|--------|
| Verified local cleanup | Only deletes files whose cloud size and SHA-256 match; refuses symlinks and unsafe paths; yields to active uploaders; uses an ETag-pinned read; writes a JSONL audit | [verify_s3_cleanup.py:86-150](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py#L86) |
| Storage repair | Dry-run by default; `--apply` required to delete | [repair_storage_blowup.sh:1-17](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/repair_storage_blowup.sh#L1) |
| Service recovery | Dry-run unless `--apply`; DB restore also needs `--restore-db` and `--yes`; skips near-empty backups | [recover_services_after_repair.sh:278-319](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/recover_services_after_repair.sh#L278) |
| DB restore | Confirmation prompt, pre-restore snapshot, `ON_ERROR_STOP` | [restore.sh:72-118](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/database/restore.sh#L72) |
| Oversized exports | Refused above 100 MiB rather than uploaded | [s3_helpers.sh:292-302](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/s3_helpers.sh#L292) |
| Cleanup root | Hard-coded to `/home/pi/cdn-auto/00_DATA` | [verify_s3_cleanup.py:156](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/verify_s3_cleanup.py#L156) |

The processed folder is kept whenever the durable copy into the queue fails or is incomplete, which is tested ([test_cleanup_routes.sh:138-166](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/lib/test_cleanup_routes.sh#L138)).

## Supply chain

| Source | Risk | Source |
|--------|------|--------|
| `curl -s https://install.zerotier.com \| sudo bash` | Unpinned, unverified remote script executed as root | [install.sh:27](https://github.com/ComDevNet/cdn-auto/blob/main/install.sh#L27) |
| `wget` of a figlet font from `raw.githubusercontent.com/.../master` | Unpinned branch; the file lands under `/usr/share/figlet/` as root | [install.sh:17-18](https://github.com/ComDevNet/cdn-auto/blob/main/install.sh#L17) |
| `pip install --break-system-packages` | Modifies the system Python; the install also pip-installs `tqdm` without a pin | [install.sh:21-24](https://github.com/ComDevNet/cdn-auto/blob/main/install.sh#L21) |
| `sudo apt update && sudo apt upgrade -y` in the installer | Full OS upgrade at install time | [install.sh:10](https://github.com/ComDevNet/cdn-auto/blob/main/install.sh#L10) |
| `requirements.txt` pins Flask 2.3.2, Werkzeug 2.3.7, Jinja2 3.1.2 and others | The processors import only `user_agents`; the web-framework pins add attack surface without use. Check current advisories before deciding to keep them | [requirements.txt:1-10](https://github.com/ComDevNet/cdn-auto/blob/main/requirements.txt#L1) |
| Manual date entry at install | `sudo date --set` with unvalidated input | [install.sh:4-7](https://github.com/ComDevNet/cdn-auto/blob/main/install.sh#L4) |

## Local services and ports

- OC4D on `127.0.0.1:3000` and ModuleGaze on `127.0.0.1:3002` are called over plain HTTP on loopback ([config/README.md:32,35](https://github.com/ComDevNet/cdn-auto/blob/main/config/README.md#L32)). This is safe only while those services stay bound to loopback. cdn-auto does not configure their binding.
- ZeroTier is installed by the root installer, which joins the device to a managed network if you run `zerotier-cli join`. Which network and what it exposes are outside this repository.
- The Pi can also run as a Wi-Fi hotspot (`hostapd`); the menu can display and change its passphrase ([wifi-password.sh](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/system/wifi-password.sh)).

## Hardening checklist

1. Add `config/oc4d/api-credentials` and `config/oc4d/database.url` to `.gitignore`; `chmod 600` both (S-1).
2. Prefer the DB-first path; leave `OC4D_API_PASSWORD` unset on devices ([configure.sh:305](https://github.com/ComDevNet/cdn-auto/blob/main/scripts/data/automation/configure.sh#L305)).
3. Use a dedicated IAM user per site, limited to the bucket prefixes above with no delete rights; rotate keys when a Pi is lost.
4. Enable default bucket encryption and block public access on both buckets.
5. Review configure inputs before saving; avoid shell metacharacters in free-text values (S-3).
6. Restrict `sudo docker` for the service user to what is needed, or provide `OC4D_DATABASE_URL` so the `sudo docker exec` fallback is never used.
7. Consider systemd hardening (`NoNewPrivileges`, `ProtectSystem`, `PrivateTmp`) after testing on a lab Pi.
8. Pin and verify installer downloads (ZeroTier, font) or vendor them.
9. Copy DB backups off the Pi to protected storage.
10. Treat a physically lost Pi as a compromise of the AWS key and OC4D data on it.

## Related Pages

- [Overview](../01-getting-started/overview.md)
- [Systemd and scheduling](../06-operations/systemd-and-scheduling.md)
- [Database backup](../06-operations/database-backup.md)
- [Runbooks](../06-operations/runbooks.md)
- [Architecture decisions](../09-decisions/adrs.md)
- [Config README](https://github.com/ComDevNet/cdn-auto/blob/main/config/README.md)
