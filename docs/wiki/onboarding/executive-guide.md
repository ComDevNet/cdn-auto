---
title: Executive Guide
description: What cdn-auto delivers, how much confidence the evidence supports, where the risks are, and what it costs to run. Written for directors and program owners; contains no code.
---

# Executive Guide

**Audience:** directors, VPs and program owners deciding whether to rely on, fund or extend this system. **Read time:** 15-20 minutes. **No code appears on this page.** Pointers to detailed pages are at the end.

## The short answer

cdn-auto is the small piece of software on each field learning server (a Raspberry Pi) that gathers evidence of how the server is used and how students performed, keeps it safe on the device when the internet is down, and sends it to the cloud when the connection returns. It is built so that **a power cut or a week without internet delays the data but does not lose it**.

It is a working, actively changed operational tool, not a finished product. The design is sound for its purpose. The main gaps are in monitoring, automated testing and dependence on a very small group of people.

## What it delivers

| Capability | Business outcome | Confidence |
|------------|------------------|------------|
| Collects server usage evidence and uploads it | Usage dashboards in the cloud can show which content is used and when | High: this is the core path and has the most testing |
| Collects student assessment results and answer keys and uploads them | Results and grading material reach cloud storage | Medium: uploads work, but the project's own notes say the cloud does not yet chart assessment results |
| Keeps working offline | No data loss from outages or power cuts; backlog clears when the link returns | High: designed in and covered by automated checks |
| Fresher data on request | An option updates the cloud picture every 15, 30 or 60 minutes instead of once a day | Medium-high: supported and checked offline; not proven in this review on a live device |
| Protects small devices | Slows down or pauses collection rather than crashing when memory or disk is low | High: automated checks cover the thresholds |
| Backs up the local student database | A recent copy is kept on the device every six hours, with a restore tool | Medium: works as designed; copies stay on the same device |
| Self-repair tools | A guided tool recovers a device whose disk filled up | Medium: recent; used after a real incident class |

## How it works, in one picture

```mermaid
%%{init: {'theme':'base','themeVariables':{'primaryColor':'#1e293b','primaryTextColor':'#e2e8f0','primaryBorderColor':'#475569','lineColor':'#94a3b8','secondaryColor':'#0f172a','tertiaryColor':'#111827','background':'#0b1020','edgeLabelBackground':'#0b1020'}}}%%
flowchart LR
  A["Field server<br/>learning content"] --> B["Collects evidence<br/>on a schedule"]
  B --> C[("Safe holding area<br/>on the device")]
  C --> D["Sends when online<br/>and allowed"]
  D --> E[("Cloud storage")]
  E --> F["Dashboards"]
  C -. "kept until the cloud<br/>copy is proven identical" .-> G["Tidy-up"]
  style A fill:#1e293b,stroke:#475569,color:#e2e8f0
  style B fill:#0f2a44,stroke:#3b82f6,color:#bfdbfe
  style C fill:#2a1a0b,stroke:#a16207,color:#fde68a
  style D fill:#0f2a44,stroke:#3b82f6,color:#bfdbfe
  style E fill:#052e1c,stroke:#16a34a,color:#bbf7d0
  style F fill:#1e293b,stroke:#475569,color:#e2e8f0
  style G fill:#1e1b3a,stroke:#7c3aed,color:#ddd6fe
```

Collecting and sending are deliberately separate jobs. The holding area between them is what makes the system tolerant of the conditions in the field.

## Maturity and evidence

| Signal | What the repository shows |
|--------|---------------------------|
| History | About 300 recorded changes since late 2023, with a concentrated burst of reliability work in autumn 2026 |
| Automated checks | Seven check suites that run without a device, internet or cloud account; they pass in the reviewer's trial run |
| Automatic test runs | **None.** Nothing runs the checks automatically on each change |
| Documentation | Detailed internal reference, runbooks and this wiki; some older documentation disagrees with the software in a few places and has been flagged |
| Live verification | Not performed in this review; operating procedures are described from the software, not from a tested field device |

## Risks

Ratings are the reviewer's judgment from reading the software, not measured incident data.

| Risk | Likelihood | Impact | What reduces it |
|------|-----------|--------|-----------------|
| **Silent failure on a device.** A device with expired cloud credentials looks healthy locally; nothing alerts staff remotely | Medium | High (missing data for weeks) | Add fleet monitoring that reads each device's status markers; schedule status checks |
| **Key-person dependence.** Roughly four in five recorded changes come from one contributor | Medium | High | Document ownership, pair on changes, use this wiki's onboarding guides |
| **Lost or stolen device.** The cloud access key and student data live on the device | Low-medium | High | Per-site restricted cloud accounts, key rotation procedure, device encryption policy |
| **Student data handling.** Uploads include per-student results and, judging by the log format, visitor network addresses | Certain (by design) | Medium-high | Confirm privacy and retention policy; restrict cloud access |
| **Disk fills up.** An earlier defect caused very large files; it is fixed, with a size limit and a repair tool, but the storage can still fill on a stalled link | Medium | Medium | Monitoring; verified tidy-up; keep the repair procedure current |
| **Installation sources.** The installer downloads and runs third-party scripts without version pinning | Low | High | Pin or vendor the downloads |
| **Backups share the device's fate.** Database backups are on the same device and are not copied elsewhere | Medium | High if the device is lost | Off-device copy process |
| **Cloud side not charting everything.** The project's notes say assessment and module-session uploads are stored but not yet shown in dashboards | High (today) | Medium | Cloud work in the sister project; not a device issue |
| **No automatic testing.** A regression could ship unnoticed | Medium | Medium | Add an automated test run on each change |

Full security review: [Security](../08-security/security.md).

## Cost and effort

The repository does not contain cost figures, so none are given here. The cost drivers are:

| Driver | Nature |
|--------|--------|
| Cloud storage and transfer | Small text files; scales with the number of devices and how often they send |
| Device hardware and replacement | One small computer per site; lost or damaged units need re-imaging |
| Connectivity | Uses whatever uplink the site has; designed to cope with poor links |
| Licences | None evident; the software relies on open-source and free tools |
| People time | Installation and configuration by a technician; periodic checks; incident recovery; ongoing development |

The setup guidance puts a single device installation in the hands of a field technician using a guided menu, with a documented sequence for installing, configuring and verifying ([Runbooks](../06-operations/runbooks.md)). Recovering a full device is a documented, guided procedure rather than an on-site rebuild.

## Investment thesis

The reliability foundation is in place and recently strengthened. The best next investments, in order of value:

1. **Remote visibility.** One place that shows which devices have reported recently and which have not. This converts the largest risk (silent failure) into a routine alert.
2. **Automatic testing on every change.** Low cost, because the checks already exist.
3. **Reduce key-person risk.** Shared ownership and use of the onboarding material.
4. **Close the cloud gap.** Make assessment and module-session data visible in dashboards so the value of the uploads is realized.
5. **Security hygiene.** The short list of fixes in the security page: secret-file handling, pinned installers, off-device backups.

## Decisions you may be asked to make

| Decision | Considerations |
|----------|----------------|
| Rely on near-real-time freshness for programs | Supported, but each update repeats the day so far; uses more data than a daily update |
| Expand to more sites | Depends on remote visibility and a standard device image; the software assumes a fixed install location |
| Approve data retention and privacy posture | Student-level results are uploaded; policy should be explicit |
| Fund cloud-side charting of assessments | Value realized only when the cloud side shows the data |

## Where to read more

- [Overview](../01-getting-started/overview.md) for the capability summary
- [Architecture decisions](../09-decisions/adrs.md) for why the system is built this way
- [Runbooks](../06-operations/runbooks.md) and [Troubleshooting](../06-operations/troubleshooting.md) for how incidents are handled
- [Security](../08-security/security.md) for the detailed risk register
- [Testing guide](../07-testing/testing-guide.md) for what is and is not verified
- [Product manager guide](./product-manager-guide.md) for the user-level view

## Related Pages

- [Onboarding hub](./index.md)
- [Staff engineer guide](./staff-engineer-guide.md)
- [Product manager guide](./product-manager-guide.md)
- [Security](../08-security/security.md)
- [Architecture decisions](../09-decisions/adrs.md)
