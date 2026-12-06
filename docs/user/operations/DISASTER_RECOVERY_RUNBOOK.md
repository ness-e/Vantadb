---
title: VantaDB Disaster Recovery Runbook
kind: runbook
status: active
description: This runbook covers incident response and recovery procedures for VantaDB production deployments. It assumes a single-node embedded deployment (the primary deployment model). Multi-node replication is not yet supported
tags: [vantadb, operations, dr]
---

# VantaDB Disaster Recovery Runbook

> **Actualizado 2026-08-22 — comandos verificados contra cli.rs**

## Overview

This runbook covers incident response and recovery procedures for VantaDB production deployments. It assumes a **single-node embedded deployment** (the primary deployment model). Multi-node replication is not yet supported.

---

## 1. Incident Severity Levels

| Level | Label | Impact | Response Time |
|-------|-------|--------|---------------|
| **SEV-1** | Critical | Data loss, complete outage | Immediate |
| **SEV-2** | High | Partial functionality lost | 1 hour |
| **SEV-3** | Medium | Degraded performance, minor data inconsistency | 4 hours |
| **SEV-4** | Low | Non-urgent anomaly | Next business day |

---

## 2. Recovery Procedures

### 2.1 SEV-1: Data Directory Missing or Corrupted

**Symptoms:**
- Engine fails to open with `IO error` or `corrupted data`
- WAL replay fails
- Startup crashes during index rebuild

**Diagnosis:**

```bash
# Check data directory integrity
ls -la /var/lib/vantadb/data/
vanta-cli doctor -d /var/lib/vantadb/data/
vanta-cli status -d /var/lib/vantadb/data/

# Check system logs
journalctl -u vantadb-server --since "1 hour ago" --no-pager
```

**Recovery:**

1. **Stop the service immediately** to prevent further writes:

   ```bash
   sudo systemctl stop vantadb-server
   ```

2. **Create a forensic copy** of the damaged directory:

   ```bash
   cp -a /var/lib/vantadb/data /var/lib/vantadb/data.corrupted-$(date +%F-%H%M)
   ```

3. **Restore from latest backup** (the target directory must be empty or use `--force` to overwrite):

   ```bash
   vanta-cli restore --in /backups/vantadb-latest --rebuild --force --db /var/lib/vantadb/data
   ```

4. **Verify restored data:**

   ```bash
   vanta-cli doctor -d /var/lib/vantadb/data/
   vanta-cli count -d /var/lib/vantadb/data/ --namespace <primary-ns>
   ```

5. **Restart the service:**

   ```bash
   sudo systemctl start vantadb-server
   ```

**If no backup exists (total loss):**
1. Document the extent of data loss
2. Determine the last known good state from application logs
3. Rebuild the database from source data (re-ingest documents, re-index)
4. Implement backup policy immediately after recovery (see [BACKUP_POLICY.md](BACKUP_POLICY.md))

---

### 2.2 SEV-1: Engine Crash Loop

**Symptoms:**
- Service repeatedly crashes on startup
- `systemctl status` shows `failed` state
- Journal shows process exit or panic

**Diagnosis:**

```bash
# Check recent logs
journalctl -u vantadb-server --since "1 hour ago" --no-pager | tail -100

# Attempt manual startup to see error
sudo -u vantadb vanta-cli server --http -d /var/lib/vantadb/data/
```

**Common causes:**

| Log Pattern | Likely Cause | Fix |
|-------------|-------------|-----|
| `Cannot acquire lock` | Another process holds the data dir lock | Kill stale process, or wait 1s for timeout |
| `Permission denied` | Wrong user/group on data files | `chown -R vantadb:vantadb /var/lib/vantadb/data` |
| `Out of memory` / `Killed` | Memory limit exceeded | Reduce `MemoryMax=` in systemd or container limits |
| `Address already in use` | Port conflict | Change `--port` or kill existing process |
| `Corrupted WAL segment` | WAL file corruption | See §2.3 |

**Recovery:**
1. Identify and fix the root cause from the table above
2. If the engine starts but crashes during index rebuild, try:

   ```bash
   # Rebuild indexes before starting the server
   vanta-cli rebuild-index -d /var/lib/vantadb/data/
   ```

3. If WAL corruption blocks startup, rename WAL files and let the engine start without replay (data since last flush is lost):

   ```bash
   mv /var/lib/vantadb/data/*.wal /tmp/wal-corrupted/
   ```

4. Verify with `doctor` and restart:

   ```bash
   sudo systemctl start vantadb-server
   ```

---

### 2.3 SEV-2: WAL Corruption

**Symptoms:**
- Engine logs `WAL corruption detected` during startup
- `doctor` reports inconsistent WAL state
- Some recent writes may be missing

**Recovery:**

```bash
# Stop service
sudo systemctl stop vantadb-server

# Confirm the corruption report with health diagnostics
vanta-cli doctor -d /var/lib/vantadb/data/

# Safe automatic repairs (dry-run by default — lists what would be fixed,
# changes nothing; `--force` creates missing database/data directories only):
vanta-cli doctor --fix -d /var/lib/vantadb/data/
vanta-cli doctor --fix --force -d /var/lib/vantadb/data/

# Native WAL repair is NOT available via doctor --fix (it only creates
# missing directories; it never deletes or rebuilds WAL segments or user
# data — those steps stay manual).
# If doctor reports inconsistent WAL state:
# 1. Remove corrupted WAL segments (data since last flush is lost)
mv /var/lib/vantadb/data/*.wal /tmp/wal-corrupted/

# 2. Verify data integrity
vanta-cli doctor -d /var/lib/vantadb/data/

# 3. Rebuild indexes (WAL replay was skipped)
vanta-cli rebuild-index -d /var/lib/vantadb/data/

# 4. Restart
sudo systemctl start vantadb-server
```

**Post-recovery:**
- Compare current count with expected count
- Re-ingest any lost data from the source
- Check storage health (see §3)

---

### 2.4 SEV-2: Query Performance Degradation

**Symptoms:**
- Search latency > 2x baseline
- CPU usage at 100% for extended periods
- System logs show compaction backpressure

**Diagnosis:**

```bash
# Check database status
vanta-cli status -d /var/lib/vantadb/data/
vanta-cli stats -d /var/lib/vantadb/data/ --json

# Check system metrics
htop
iostat -x 1 5
```

**Recovery:**
1. **Rebuild HNSW index** (rebuilds BFS layout for cache locality):

   ```bash
   vanta-cli rebuild-index -d /var/lib/vantadb/data/
   ```

2. **Monitor compaction settings** — ensure the engine is not under compaction pressure:

   ```bash
   vanta-cli stats -d /var/lib/vantadb/data/ --json | grep compaction
   ```

3. **Adjust thread pool** to match available cores:

   ```bash
   export VANTADB_MAX_BLOCKING_THREADS=$(nproc)
   ```

4. **Check memory pressure** — if RSS is near `MemoryMax`, reduce `memory_limit`:

   ```bash
   export VANTADB_MEMORY_LIMIT=2147483648  # 2GB
   ```

---

### 2.5 SEV-3: Inconsistent Index

**Symptoms:**
- Text search returns fewer results than expected
- `doctor --deep` reports index inconsistencies
- `audit-index` finds mismatches between canonical records and the index

**Recovery:**

```bash
# Audit the text index
vanta-cli audit-index -d /var/lib/vantadb/data/ --deep

# Repair if inconsistencies are found
vanta-cli repair-text-index -d /var/lib/vantadb/data/

# Rebuild all indexes for thorough fix
vanta-cli rebuild-index -d /var/lib/vantadb/data/
```

---

### 2.6 SEV-3: Backup Failure

**Symptoms:**
- `vanta-cli backup` fails with an error
- Backup file is smaller than expected

**Diagnosis:**

```bash
# Check backup command output
vanta-cli backup --out /backups/vantadb-$(date +%F) 2>&1

# Light integrity check on an existing backup (see "Daily Backup Verification" in §3)
cat /backups/vantadb-latest/MANIFEST.json | python3 -m json.tool
```

> **Note:** `vanta-cli restore --in <backup> --db <target> --dry-run`
> validates a backup without touching the target (exit 0): checks the backup
> exists, is a directory, is non-empty, and that `MANIFEST.json` parses when
> present; reports total size, lists the files that would be restored, and
> reports target conflicts (existing target needs `--force`). It does NOT
> verify per-file CRCs nor open the database — to prove restorability fully,
> restore it to a temporary directory and run `doctor` — see the verified
> procedure in §3.1.

**Recovery:**
1. Ensure the backup target directory exists and is writable:

   ```bash
   ls -ld /backups/
   touch /backups/test-write && rm /backups/test-write
   ```

2. Check disk space:

   ```bash
   df -h /backups/
   ```

3. For the Fjall backend, backup requires a quiet moment — stop writes temporarily:

   ```bash
   sudo systemctl stop vantadb-server
   vanta-cli backup --out /backups/vantadb-$(date +%F)
   sudo systemctl start vantadb-server
   ```

4. Update backup automation (see [BACKUP_POLICY.md](BACKUP_POLICY.md))

---

## 3. Health Checks

### Scheduled Checks

| Frequency | Check | Command |
|-----------|-------|---------|
| Every 5 min | Service health | `curl -f http://localhost:8080/health` |
| Every 15 min | Database integrity | `vanta-cli doctor -d /data` |
| Every hour | Record count baseline | `vanta-cli count -d /data --namespace <ns>` |
| Every day | Deep index audit | `vanta-cli audit-index -d /data --deep` |
| Every day | Backup verification | See [Daily Backup Verification](#daily-backup-verification) below |

### Daily Backup Verification

> Verificado end-to-end 2026-08-22 contra `vanta-cli` (sandbox temporal, procedimiento validado en GOV-A3).

**Full procedure** (preferred — proves the backup actually restores):

1. **Back up the live database:**

   ```bash
   vanta-cli backup --db /var/lib/vantadb/data --out /tmp/verify-backup
   ```

   This writes a `MANIFEST.json` with per-file CRC32C checksums.

2. **Restore to a temporary directory** (never the live data dir):

   ```bash
   vanta-cli restore --in /tmp/verify-backup --force --db /tmp/verify-restore
   ```

3. **Run health diagnostics on the restored copy** (must exit 0):

   ```bash
   vanta-cli doctor -d /tmp/verify-restore
   ```

4. **Compare record counts and spot-check a record** via `get` against the restored DB:

   ```bash
   vanta-cli count -d /var/lib/vantadb/data --namespace <ns>
   vanta-cli count -d /tmp/verify-restore --namespace <ns>
   vanta-cli get -d /tmp/verify-restore --namespace <ns> --key <known-key>
   ```

5. **Clean up:** `rm -rf /tmp/verify-backup /tmp/verify-restore`

**Light variant** (accepted when there is no space/time for a full restore):

```bash
# MANIFEST.json must exist and every file entry must carry name, size, and crc32c
cat /backups/latest/MANIFEST.json | python3 -m json.tool
```

If any file entry is missing or its `crc32c` field is absent, treat the backup as unverified and run the full procedure.

> **Native backup verification (`restore --dry-run`): AVAILABLE.**
> Quick pre-check without touching the target:
>
> ```bash
> vanta-cli restore --in /backups/latest --db /tmp/verify-restore --dry-run
> ```
>
> (lists files + size + conflicts, exit 0, target untouched).
> Until per-file CRC verification lands, the full restore procedure above is
> still the only way to prove restorability.

### Prometheus Alert Rules

```yaml
groups:
  - name: vantadb
    rules:
      - alert: VantaDBDown
        expr: up{job="vantadb"} == 0
        for: 1m
        labels: { severity: critical }

      - alert: VantaDBHighLatency
        expr: histogram_quantile(0.95, rate(vantadb_search_duration_seconds[5m])) > 0.5
        for: 5m
        labels: { severity: warning }

      - alert: VantaDBMemoryPressure
        expr: process_resident_memory_bytes{job="vantadb"} > 3.5e9
        for: 5m
        labels: { severity: warning }
```

---

## 4. Backup Strategy Summary

| Strategy | RPO | RTO | Method |
|----------|-----|-----|--------|
| Online CLI backup | 1 hour | 30 min | `vanta-cli backup --out ...` |
| Cold file copy | 0 (on stop) | 15 min | `rsync` of data directory |
| Automated schedule | 1 hour | 30 min | Cron + `backup` CLI |

See [BACKUP_POLICY.md](BACKUP_POLICY.md) for the full backup operational policy.

---

## 5. Post-Incident Checklist

After every incident:

- [ ] Document timeline (discovery, diagnosis, resolution)
- [ ] Identify root cause
- [ ] Verify backup integrity
- [ ] Update backup frequency if needed
- [ ] Add monitoring alerts if incident was not caught proactively
- [ ] If data was lost, document what and how much
- [ ] If procedure was missing from this runbook, add it
- [ ] Notify stakeholders (if applicable)
- [ ] Follow up with code fix or config change

---

## 6. Recovery Testing Schedule

| Test | Frequency | Procedure |
|------|-----------|-----------|
| Restore from backup | Monthly | Restore to a test instance, verify data |
| Failover simulation | Quarterly | Stop production, restore from backup, measure RTO |
| Index rebuild | Quarterly | Run `rebuild-index` and compare search results |
| WAL corruption recovery | Bi-annual | Inject WAL corruption in test environment, practice recovery |
| Full DR drill | Annual | Complete loss scenario: backup unavailable, rebuild from source data |

---

## 7. Contact Escalation

| Role | Contact Method | Responsibility |
|------|---------------|---------------|
| On-call engineer | PagerDuty / OpsGenie | Initial diagnosis, SEV-1/2 response |
| Database engineer | Slack / GitHub Issues | Data recovery, index repair |
| Engineering lead | Phone (if SEV-1) | Escalation, stakeholder communication |
| Security team | [GitHub Security Advisories](https://github.com/ness-e/Vantadb/security/advisories) | If data loss involves PII or credentials |

### Before you escalate: the support bundle

VantaDB ships **no telemetry**. To open a useful issue without attaching your
database, generate a support bundle:

```bash
vanta-cli support-bundle --db /var/lib/vantadb/data --out ./vanta-support.json
```

It writes one JSON file with the engine build, the compile-time features, the
platform, record/vector counts, payload **byte** totals, a disk footprint, and
one entry per namespace identified by a SHA-256 prefix (never its name). A store
that cannot be opened still produces a bundle (`opened: false` plus the redacted
error) — that is the case it exists for.

**Stop the server (or any writer) first.** A store open for writing holds an
**exclusive** lock, so a second — even read-only — open cannot take its *shared*
lock. Against a live process the `database` section comes back `opened: false`
with `Database busy` and the bundle carries only the build, platform and disk
sections — not the counts you are after.

What it never contains, and why (the same list is repeated inside the file):

| Absent | Reason |
|---|---|
| Payloads, record text | The user's data; only byte counts are reported |
| Vectors and embeddings | Invertible enough to reconstruct content |
| Raw namespace and key names | They name tenants and accounts; a SHA-256 prefix is reported instead |
| Absolute paths, hostname, username, environment | The path alone identifies a person and a machine |
| Database files, WAL segments, snapshots | Copying them is a backup, not a diagnostic |
| API keys, JWT secrets, connection strings | Credentials are never diagnostics |

A **guessable** namespace (a domain, a project name) is recoverable from its
hash prefix by dictionary — the prefix protects names that are not already
public knowledge, so review the file before posting it if your namespaces are
identifiable.

---

## 8. Appendices

### A. Quick Reference Card

```text
STOP ──► DIAGNOSE ──► RESTORE ──► VERIFY ──► RESTART
│         │            │            │
├─ systemctl stop     ├─ doctor    ├─ restore --input …  ├─ doctor
├─ forensic copy      ├─ stats     │   --force --rebuild ├─ count
└─ journalctl         ├─ audit     ├─ rebuild-index      └─ search
                                   └─ re-ingest source
```

### B. Common Commands

```bash
# Quick health
curl -f http://localhost:8080/health && vanta-cli doctor -d /data

# Full backup
vanta-cli backup --out /backups/vantadb-$(date +%F)

# Restore latest (to an empty target dir; add --force to overwrite)
vanta-cli restore --in /backups/vantadb-latest --rebuild --force --db /var/lib/vantadb/data

# Verify a backup (full procedure in §3 Daily Backup Verification)
cat /backups/latest/MANIFEST.json | python3 -m json.tool

# Index repair
vanta-cli audit-index -d /data --deep
vanta-cli repair-text-index -d /data
vanta-cli rebuild-index -d /data

# Status
vanta-cli status -d /data
vanta-cli stats -d /data --json
```

### C. Recovery Script Template

```bash
#!/bin/bash
# DR recovery script — customize paths for your deployment
set -euo pipefail

DATA_DIR="${1:-/var/lib/vantadb/data}"
BACKUP_DIR="${2:-/backups}"
NS="${3:-default}"
LOG="/var/log/vantadb-dr-$(date +%F-%H%M).log"

log() { echo "[$(date +%H:%M:%S)] $*" | tee -a "$LOG"; }

log "=== VantaDB DR Recovery ==="
log "Stopping service..."
sudo systemctl stop vantadb-server || true

log "Creating forensic copy..."
cp -a "$DATA_DIR" "${DATA_DIR}.corrupted-$(date +%F-%H%M)" || true

log "Finding latest backup..."
LATEST=$(ls -td "$BACKUP_DIR"/vantadb-* 2>/dev/null | head -1)
if [ -z "$LATEST" ]; then
    log "ERROR: No backup found at $BACKUP_DIR"
    exit 1
fi

log "Restoring from $LATEST..."
vanta-cli restore --in "$LATEST" --rebuild --force --db "$DATA_DIR"

log "Verifying..."
vanta-cli doctor -d "$DATA_DIR"
vanta-cli count -d "$DATA_DIR" --namespace "$NS"

log "Starting service..."
sudo systemctl start vantadb-server
sudo systemctl status vantadb-server --no-pager

log "=== Recovery complete ==="
```
