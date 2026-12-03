---
title: Product Manager Guide
description: What cdn-auto does for the people who use it, the journeys it supports, what it can and cannot do today, and the questions worth asking next. Written in plain language.
---

# Product Manager Guide

**Audience:** product managers and program staff. **Read time:** 15-20 minutes. This page uses plain language on purpose. Where a term has a specific meaning in this product, it is explained the first time it appears.

## What the product is

Learning servers placed in schools and community sites work without reliable internet. Someone still needs to know how those servers are being used and how students are doing. This product runs quietly on each server and does three things:

1. **Gathers** a record of what was used and, where switched on, student quiz results.
2. **Keeps it safe** on the server until it can be sent, even through power cuts or weeks without internet.
3. **Sends it** to the organization's cloud storage when the server is online and allowed to send.

From there, cloud dashboards can show usage. The promise to program teams is simple: **delays are possible, silent loss is not**.

## Who uses it

| Person | What they want | What they do with the product |
|--------|----------------|-------------------------------|
| **Field technician** | A server that reports reliably after setup | Installs it, chooses settings from a numbered on-screen menu, fixes a full server |
| **Site operator** | To know the server is healthy | Checks a one-screen status summary, asks it to send now, restores records after a problem |
| **Program or cloud analyst** | Fresh, trustworthy usage numbers | Looks at dashboards fed by what servers send |
| **Support lead** | Fewer site visits | Follows step-by-step recovery guides |
| **Developer** | To change behavior safely | Uses the technical pages, not this one |

## The main journeys

### Journey 1: Set up a new server

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#1e293b','primaryTextColor':'#e2e8f0','primaryBorderColor':'#475569','lineColor':'#94a3b8','secondaryColor':'#0f172a','tertiaryColor':'#111827','background':'#0b1020','edgeLabelBackground':'#0b1020'}}}%%
flowchart LR
  A["Technician installs<br/>the tool"] --> B["Chooses site name,<br/>server type, cloud destination"]
  B --> C["Chooses how often<br/>to gather and when to send"]
  C --> D["Tool tests that it<br/>can reach the cloud"]
  D --> E["Runs by itself<br/>from then on"]
  E --> F["Status screen shows<br/>last gathered / last sent"]
  style A fill:#1e293b,stroke:#475569,color:#e2e8f0
  style B fill:#0f2a44,stroke:#3b82f6,color:#bfdbfe
  style C fill:#0f2a44,stroke:#3b82f6,color:#bfdbfe
  style D fill:#2a1a0b,stroke:#a16207,color:#fde68a
  style E fill:#052e1c,stroke:#16a34a,color:#bbf7d0
  style F fill:#1e293b,stroke:#475569,color:#e2e8f0
```

What the technician decides during setup:

| Choice | Plain meaning |
|--------|---------------|
| Site name | A short label that appears in the names of the files sent, so analysts know which site they came from |
| Server type | Which generation of learning server this is, so the tool knows where to find its usage records |
| Cloud destination and organization | Where the files land |
| Data to include | Usage records (always), module session records (optional), quiz results (optional, only on some server types) |
| How often to gather | Options range from every 15 minutes to once a year; a daily choice covers yesterday |
| When sending is allowed | Any time, or only inside a set period such as overnight |

After setup, the tool tests the cloud connection and offers to fix permission problems. If the test fails three times, setup does not finish silently; the technician is told.

### Journey 2: A normal day

1. The server gathers usage records at the chosen rhythm, whether or not it is online.
2. Gathered records wait in a safe holding area on the server.
3. When the server is online and sending is allowed, the holding area is emptied to the cloud.
4. Later, the server tidies up its own copies, but only after confirming the cloud copy is identical.
5. Program staff see updated usage in dashboards.

### Journey 3: The internet goes away

Nothing visible changes for students. Gathering carries on. The holding area grows. When the connection returns, the server sends the backlog on its own, with no technician action. If the server is switched off, it picks up where it left off when switched back on.

### Journey 4: "Is it working?"

An operator opens the status screen and sees, in one place: the settings in force, whether the schedules are running, how many items are waiting, when data was last gathered, when it was last sent, whether the cloud is reachable, and the latest messages. This is the first stop for any question from the program team.

### Journey 5: "We need it now"

An operator can choose "send everything waiting now" from the menu. This ignores the allowed-sending hours, so it is useful before a site visit ends or when a dashboard is needed urgently.

### Journey 6: The server's storage fills up

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#1e293b','primaryTextColor':'#e2e8f0','primaryBorderColor':'#475569','lineColor':'#94a3b8','secondaryColor':'#0f172a','tertiaryColor':'#111827','background':'#0b1020','edgeLabelBackground':'#0b1020'}}}%%
flowchart TD
  A["Server is running low<br/>on storage"] --> B["Tool pauses gathering<br/>and records why"]
  B --> C["Technician runs the repair guide<br/>(shows what it would remove first)"]
  C --> D["Technician confirms the clean-up"]
  D --> E["Tool restarts the server's services"]
  E --> F["If needed: fill in missing days<br/>from the original records"]
  style A fill:#3b1d1d,stroke:#dc2626,color:#fecaca
  style B fill:#2a1a0b,stroke:#a16207,color:#fde68a
  style C fill:#0f2a44,stroke:#3b82f6,color:#bfdbfe
  style D fill:#0f2a44,stroke:#3b82f6,color:#bfdbfe
  style E fill:#0f2a44,stroke:#3b82f6,color:#bfdbfe
  style F fill:#052e1c,stroke:#16a34a,color:#bbf7d0
```

The key product behavior: **the repair tool always shows what it plans to remove before it removes anything**, and the original usage records are treated as the trusted copy.

### Journey 7: Something went wrong with student records

The product keeps a copy of the server's student records every six hours and holds the ten most recent. A technician can list the copies and restore one. Before a restore, the tool saves the current records as a safety copy and asks for confirmation, because a restore replaces what is there. It may briefly stop the main learning application during the restore.

## What it can do today

| Capability | Available now? | Notes |
|------------|----------------|-------|
| Gather usage records automatically | Yes | Works across several generations of learning server |
| Optional module session records | Yes | Switched on or off during setup |
| Quiz results and answer keys | Yes, when switched on | Sent to cloud storage; see limitations on dashboards |
| Keep working offline | Yes | Core behavior |
| Send only in chosen hours | Yes | Or any time |
| Fresher updates (15, 30 or 60 minutes) | Yes | Covers today so far, repeated each time |
| Pause itself when memory or storage is low | Yes | Resumes by itself when there is room |
| Student records backup and restore | Yes | Six-hourly copies, ten kept, on the same server |
| Guided repair and recovery | Yes | Dry-run first |
| Fill in missing days | Yes | Compares what the cloud has with the original records |
| Status screen | Yes | One screen |
| Remote alerts when a server stops reporting | **No** | Not part of this product |
| Support for the Kolibri learning platform | **No** | Removed from what is sent |
| Production use on a Windows computer | **No** | Learning servers only |

## Known limitations

These are the points most likely to surface in program conversations.

1. **Not every upload reaches a dashboard.** The project's own notes say only the usage records feed the usage dashboard today. Quiz results and module session records are stored safely in the cloud but are not yet displayed there. This is a cloud-side matter, not a fault on the server. (Source: the wiki's integration notes; the cloud side was not re-checked in this review.)
2. **A silent server looks healthy on site.** If its cloud permission expires, the server keeps gathering and the status screen shows the problem only to someone looking at it. There are no remote alerts.
3. **Data can be a day behind** on the daily option, because it covers yesterday. Choose a fresher option for same-day visibility.
4. **Fresher options repeat the day so far.** Each update contains everything from midnight to now, so sending volume rises through the day.
5. **Missing past days need an action.** The fresher options do not re-send earlier days. A technician runs the fill-in-missing-days step.
6. **Servers can fill up.** An earlier defect made files grow very large. It is fixed and guarded by a size limit, but a server that cannot send for a long time can still run low on storage. Repair guides exist and need a person.
7. **Tidy-up is cautious.** The server only removes its own copies once the cloud copy is proven identical, so storage use falls slowly and files that keep changing stay longer.
8. **Backups live on the same server.** If the whole server is lost, so are its backups, unless someone copies them off.
9. **Setup assumes a standard server layout.** The tool expects a specific home location, so non-standard installs may not work.
10. **Quiz results may be filed under "unassigned".** If a student cannot be matched to a cloud record, the result is still sent but filed under a catch-all label until an administrator assigns it.
11. **No automatic testing before changes ship.** Quality relies on checks developers run by hand.

## Data and privacy in plain terms

- The server holds student and quiz information, plus the credentials it uses to reach the cloud.
- What gets sent includes usage records (which, judging by their format, include visitor network addresses and device types) and, if switched on, per-student quiz results and answer keys.
- A lost or stolen server should be treated as a security incident: its cloud permission should be replaced.
- Ask your privacy owner to confirm what is acceptable to store and for how long.

Details: [Security](../08-security/security.md).

## Settings an operator can change

| Setting | What it does |
|---------|--------------|
| How often to gather | Chooses the time period each file covers and how current the cloud picture is |
| Sending hours | When the server may send |
| Module session records on or off | Adds or removes that data type |
| Quiz results on or off | Adds or removes that data type (available on some server types only) |
| Cloud destination and organization | Where files land and under which organization |

The guided menu explains each choice at setup.

## Frequently asked questions

**Why didn't the dashboard update?** First check that usage records were sent (status screen: last sent). Quiz results and module sessions alone may not move the usage dashboard today.

**Why is the waiting list growing?** The server is probably offline, or outside its sending hours. It will send when conditions allow.

**Can we get it faster than daily?** Yes, choose a 15, 30 or 60 minute option. Expect more data to be sent.

**Can we get past days we missed?** Yes, ask a technician to run the fill-in-missing-days step.

**What if a server fills up?** Follow the repair guide. It shows what it would remove before it removes anything.

**What happens to data if power fails mid-send?** The item goes back to the waiting list and is sent again. Nothing is deleted from the server until the cloud copy is proven identical.

**Can we run it on a Windows laptop for a real site?** No. It is for the learning servers.

**How would we know a server stopped reporting?** Today, only by looking at its status screen or noticing a gap in the dashboard. This is the most useful improvement to consider.

## Questions to take to your next planning discussion

1. Do program teams need a remote view of which servers have not reported in the last day?
2. When will quiz results and module sessions be shown in cloud dashboards, and does the program need them earlier?
3. Which sites need fresher-than-daily updates, and is the extra sending volume acceptable at their connection speed?
4. Who owns the policy for student-level data, and for how long may it be kept in cloud storage?
5. What is the plan to copy student-record backups off each server?

## Where this comes from

This page summarizes the technical wiki. For depth: [Overview](../01-getting-started/overview.md), [Runbooks](../06-operations/runbooks.md), [Troubleshooting](../06-operations/troubleshooting.md), [Upload and S3](../03-data-pipeline/upload-and-s3.md).

## Related Pages

- [Onboarding hub](./index.md)
- [Executive guide](./executive-guide.md)
- [Overview](../01-getting-started/overview.md)
- [Runbooks](../06-operations/runbooks.md)
- [Security](../08-security/security.md)
- [Upload and S3](../03-data-pipeline/upload-and-s3.md)
