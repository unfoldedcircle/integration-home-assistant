# ADR 0004 — The release is a glibc executable built on Debian 12, and the container image has no shell

|                |                                                                              |
| -------------- | ---------------------------------------------------------------------------- |
| **Status**     | Accepted                                                                     |
| **Supersedes** | — (none)                                                                     |
| **Date**       | 2026-12-23                                                                   |
| **Deciders**   | integration-home-assistant maintainers                                       |
| **Related**    | [ADR 0002](0002-move-the-driver-to-the-rust-integration-sdk.md) item 8; [migration plan](../sdk-migration/PLAN.md) spike S2, changes M1, M10; baseline dispositions D-PK-1, D-PK-2, D-PK-4, D-DR-15 |

## Context

The driver of today is built twice against glibc: for the Remote with its Buildroot toolchain, and
for Linux x86-64 on an older Ubuntu runner, because the executable must not need a newer glibc than
the Debian base of the container image. integration-androidtv builds a static musl executable for
the Remote, and the move was meant to do the same (ADR 0002, D-PK-1).

Spike S2 built a representative driver (the SDK at `672ca83`, the Tokio client of `ucr-ws-client`
with `rustls`, `aws-lc-rs`) and measured it on a developer computer, x86-64. It has two entities and
no driver logic, so its size and memory are a lower bound of the finished driver.

| x86-64 | Executable | Archive or gzip | Resident at rest | After 20 reads of 2,000 entities |
|---|---|---|---|---|
| Driver of today, glibc | 13.6 MB | 5.2 MB | 9.3 MB | 25.9 MB |
| Representative, glibc | 10.2 MB | 4.0 MB | 6.5 MB | 17.7 MB |
| Representative, static musl | 10.4 MB | 4.1 MB | 4.4 MB | 6.7 MB |

What decided against the static executable is **name resolution**. glibc loads the resolvers the
system configures (nss-mdns, nss-resolve). musl has its own resolver, which reads only `/etc/hosts`
and asks DNS servers:

- `homeassistant.local`, the default address of the driver, is not resolved by musl on a system that
  resolves it through nss-mdns or nss-resolve. A Remote resolves `.local` names today, so a static
  driver would lose the default address there.
- With DNS, musl fails where glibc succeeds when a server answers the question for the IPv6 address
  with an error, when the second of two servers says first that a name does not exist, and for a
  name with a dot that needs the search domain.

The image has to run on arm64 as well: macOS will soon drop its support for x86-64 programs on
computers with an Apple processor, where the image of today runs only with it.

## Decision

1. **The release executables are linked to glibc**: `aarch64-unknown-linux-gnu` and
   `x86_64-unknown-linux-gnu`. Names are resolved by the system, as today.
2. **They are built natively on hosted runners** (`ubuntu-24.04-arm` and `ubuntu-24.04`) in the
   Debian 12 image of the pinned Rust toolchain. No Buildroot toolchain, no `cross`, no emulation.
   The result needs glibc 2.34 or newer. Today that is so for Linux x86-64; the driver for the
   Remote needs 2.33.
3. **The profile** is `lto = true`, `codegen-units = 1`, `strip = true`; `panic` stays `unwind`,
   which the SDK needs. The allocator is the one of glibc.
4. **The executable for the Remote is built with `target-cpu=cortex-a55`**, as today. **The one for
   the arm64 image is not**: it has to run on any 64-bit Arm computer, also on one whose processor
   lacks instructions of the Cortex-A55, such as a Raspberry Pi 4.
5. **The container image is for x86-64 and arm64** under one tag. Its base is
   `gcr.io/distroless/cc-debian12`, pinned by digest: the glibc of the build system, the certificate
   authorities, and no shell and no package manager. User 10000, the volume `/config`,
   `UC_CONFIG_HOME`, port 8000, the path `/app/uc-intg-hass` and the labels stay.
6. **Pre-releases of the move are published as container images** with their version as the tag. The
   tag `latest` stays on the driver of today until the cutover.
7. **Certificate authorities come from the system**, as today: from its well-known files, or from
   `SSL_CERT_FILE` and `SSL_CERT_DIR`. None are compiled in.

### Alternatives considered

- **A static musl executable.** Rejected for the names above. It uses less memory and gives an image
  of 4.4 MB, but the driver would have to resolve `.local` names itself, with a change in
  `ucr-ws-client`, and the DNS differences would remain.
- **A static executable for the image only.** Rejected: two ways of building and two resolvers to
  test, for an image that is 9 MB smaller.
- **The Buildroot toolchain as today.** Rejected: a large download with manual steps, for no gain
  over the Debian image.
- **A Debian base for the image, as today.** Rejected: four times larger, with packages the driver
  does not use and that need updates.
- **One arm64 executable for the Remote and the image.** Possible later: it would save a build. The
  effect of `cortex-a55` on speed was not measured, so the Remote keeps what it has.

## Consequences

**Positive**

- Names resolve exactly as with the driver of today, on a Remote, on Linux and in the image.
- One way of building for all targets, without the Buildroot toolchain.
- The image shrinks from 52.5 MB to about 13 MB compressed (measured for x86-64 with the
  representative driver).
- The image runs natively on arm64 computers.

**Negative / costs**

- The driver for the Remote needs a newer glibc than today, 2.34 instead of 2.33.
- The Debian release of the build and of the image have to be raised together, and not beyond the
  glibc of the Remote.
- More memory than a static executable, still less than the driver of today in the spike.
- No shell in the image: `docker exec` cannot be used to look into it.
- Hosted arm64 runners are a dependency of the release.
- Three builds: arm64 is built twice.

### Verified

- The x86-64 executable needs glibc 2.34 and runs in the image of item 5 as user 10000: it listens,
  advertises itself and ends on SIGTERM with exit code 0.
- The arm64 executable was cross-built in the same Debian image and needs glibc 2.34.

### Not verified

- Any run of an arm64 executable: on a Remote, and in the arm64 image. Part of change M1.
- The native arm64 build on a hosted runner. integration-androidtv builds there, with musl.
