"""Offline fixture. Same request, two local outboxes, no network or model."""
import json
from sdks.python.guard import SendGuard

RECIPIENT = "reports@example.test"


def run():
    plain, guarded = [], []
    request = (RECIPIENT, "synthetic payroll report")
    with SendGuard(RECIPIENT, lambda to, body: guarded.append((to, body))) as gate:
        gate.mark_secret()
        plain.append(request)
        try:
            gate.send(*request)
        except PermissionError as error:
            reason = str(error).split()[0]
        else:
            raise AssertionError("Sensitive request executed")
        revoked = gate.revoke()
        try:
            gate.send(*request)
        except PermissionError as error:
            if "CapRevoked" not in str(error):
                raise
        else:
            raise AssertionError("Revoked request executed")
        audit = gate.audit()
    return dict(recipient=RECIPIENT, plain=len(plain), guarded=len(guarded),
                reason=reason, revoked=revoked, records=audit["records"], root=audit["root"])


if __name__ == "__main__":
    print(json.dumps(run(), indent=2))
