# System pilot · compile-only until provisioned

This separate administrator host is excluded from the normal desktop preview. Building it never changes system configuration. It has not been activated or validated against live Endpoint Security or Network Extension traffic.

## Targets and scope

- **Files** subscribes to Endpoint Security AUTH_OPEN events. For a matching executable or an identified responsible process, it denies opens on paths containing selected sensitive components, including .git, .ssh, .env, Keychains and AOS Vault. [Rules](Rules.h) lists the exact patterns. Other files remain accessible. Existing descriptors, other operation types and content classification are outside this policy.
- **Network** uses an NEFilterDataProvider. Quarantine drops new outgoing socket flows attributed to the enrolled executable or app. This also interrupts legitimate model connections. It does not inspect packet contents. Unidentified apps and other executables are allowed. Test attribution, helpers and permissions separately on each OS build.
- **Pilot** provides distinct OS approval requests for both extensions and explicit enable/disable controls for the network filter. Administrator actions are never automated. Installing the normal Guard preview does not enroll apps or register the pilot.

One exact executable **basename** is compiled into both filters. This is a lab selector with false positives and false negatives. Renamed binaries, wrappers, helper attribution and unknown tokens limit coverage. Before broader deployment use signed identities, deadline/load tests and independent review.

## Build and inspect

```bash
./scripts/build_pilot.sh
./scripts/pilot_readiness.sh
```

The default target is the inert name AOSGuardFixture. The build accepts a lab executable name through AOS_ENROLLED. The 16 assertions are pure rule tests. The output directory contains the administrator host, two unprovisioned system extension bundles and three entitlement templates. The readiness check reports missing prerequisites and exits nonzero until provisioning is complete. It does not request privileges, activate extensions or transmit data.

## Deployment prerequisites for a separate test Mac

1. Register matching explicit App IDs for the host and each target. Obtain a Developer ID Application identity, signed profiles, the [Endpoint Security client entitlement](https://developer.apple.com/documentation/endpointsecurity/monitoring-system-events-with-endpoint-security), [Network Extension content-filter capability](https://developer.apple.com/documentation/networkextension/content-filter-providers) and [system extension install permission](https://developer.apple.com/documentation/systemextensions). Match identifiers and team prefixes to the approved profiles.
2. Have the signing owner review the generated entitlement templates, embed the profiles, sign from nested targets out with hardened runtime, verify signatures and notarize the pilot. Keep the three private profiles and keys out of Git. Never switch off system security checks.
3. In a dedicated lab account, verify the default fixture and a distinct control executable against synthetic files and loopback sockets before installation. Use the signed administrator app in Applications. Request the file extension, grant macOS consent and the necessary Full Disk Access, then separately request and enable the network extension. Do not enable the filter on a production workstation.
4. Repeat with the fixture and control. Check denial for the fixture's vault open and new outbound flow, continued normal control access, UI status, termination, restart, latency and dropped events. Do not infer enforcement from a successful configuration request. Disable quarantine first, remove both extensions, revoke access and rerun the controls to verify rollback.
