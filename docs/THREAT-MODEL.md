# Threat model

What pixel-factor protects, from whom, and where it stops. Drawn from [spec.md](spec.md); the byte-level detail is in [core-format.md](core-format.md). Early and unaudited: treat every claim here as a design intent to be checked, not an assurance.

## What is protected

| Asset | Where it lives | Why it matters |
|---|---|---|
| The tap sequence | Only in the user's memory | It is the secret. Everything else exists to avoid revealing it. |
| The pepper | A KMS or HSM that performs the HMAC | Every offline check of a guess needs it. |
| The record | The service's database | Safe to store only while the pepper stays separate. |

## Trust boundaries

```
Client (tap page)  --taps, in width units-->  Service (core)  --HMAC request-->  KMS (pepper)
                                                   |
                                               Record store
```

- The client is untrusted. It sends taps and nothing else; it never sees offsets, the pepper or a verification result beyond yes or no.
- The record store is assumed to leak eventually.
- The KMS is the one component whose compromise changes the outcome.

## Attackers

| Attacker has | Can do | Cannot do |
|---|---|---|
| The database only | Read every field of every record, including the first point's position within its cell. | Test a single guess offline. Each offset key and the verifier need the pepper. |
| The login endpoint only | Submit guesses online. | Learn which tap was wrong. The answer is one yes or no for the whole sequence. |
| The database and the pepper | Guess offline, starting with the most likely points on the image. | Nothing stops this. The sequence falls in time; Argon2id only slows it. Out of scope: protect the pepper. |
| A view of the user's screen or hand | Watch the sequence being entered. | Not addressed. See "Not addressed" below. |

## What the design does about it

| Property | Mechanism |
|---|---|
| No offline guessing without the pepper | The verifier is an HMAC under the pepper over an Argon2id hash of every cell index. |
| No per-tap signal from the record | One verifier covers the whole sequence. Offsets after the first are encrypted with keys chained through the earlier indices, with no authentication tag, so a wrong key still yields a plausible offset. |
| No per-tap signal from the endpoint | `verify` returns only match or no match. Anything wrong with the taps is a no match, never an error. The final comparison is constant time. |
| Revisits are hidden | Each position gets its own key, so a repeated point does not repeat in the record. |
| The tap count is hidden | Every record holds 31 offset slots, with random fill after the last tap. Verification tries the submitted count in full whatever the enrolled one, so neither the record nor timing shows it. Only the documented minimum is public. |
| A record cannot be moved to another image or tolerance | The image id, r and aspect are bound into every key and the verifier. |
| Pepper rotation | Each record names the pepper version it uses. |
| Derived secrets are wiped | Every heap buffer the core fills from the taps, Argon2id's working memory included, is wiped before it is freed, on error paths too. A test with a checking allocator enforces it. |

## Known limits

- **The secret space is small.** About 44 theoretical bits at the default tolerance, and less in practice, because people favour the same points on an image. The working assumption is a loss of a third to a half. The pepper and rate limiting carry the security, not the key derivation function.
- **The first offset is in the clear.** It shows where the first point sits within its cell, never which cell.
- **Hotspots are estimated, not measured.** No user study has been run.
- **Lockout can be used to keep a user out.** Failures are remembered for a day, so once a lock expires one wrong try renews it. Anyone who knows a username and can reach the tap step can keep that user locked with about 24 requests a day. Per-source throttling does not stop this; the defence is to place the tap step after the possession factor (see below).
- **Memory holds the taps while a request runs, and the request body afterwards.** The core wipes what it derives from the taps (indices, keystreams, the Argon2id memory and the stretched value) before freeing it. But the HTTP stack frees the request body, which holds the taps, without wiping it, and the JVM cannot wipe the plugin's copy. Values on the stack are not wiped. See spec section 19.
- **The KMS sees the cell indices.** Each keystream message holds the indices of the earlier taps, so the KMS, its client and anything logging its requests learn all but the last. Issue #46 proposes hashing each message with the salt first.
- **A tampered record can still cost the most the core allows.** Each record names its own Argon2id settings. The core refuses any above 1 GiB, 16 iterations or parallelism 16, so someone who can write to the database can make a sign-in cost at most that, not exhaust the server. Size the service for `PF_MAX_CONCURRENT` such verifications if that matters (see [OPERATIONS.md](OPERATIONS.md#deploy)).
- **Unaudited.** No independent cryptographic review has been done.

## What the operator must provide

The core cannot enforce these. An integration that skips one loses the protection above.

- The pepper in a KMS or HSM that performs the HMAC, never in application configuration.
- Rate limiting and lockout on the login endpoint.
- Transport security between the client, the service and the KMS.
- A possession factor alongside this one. It is a knowledge factor, not a sole factor.
- That possession factor checked first, before the tap step. Only someone who has passed it can then record a failure, so a stranger with a username cannot lock its owner out. A password does not serve: it is a second knowledge factor, so it neither makes the sign-in two-factor nor belongs in a flow the taps replace it in.
- A reset path that proves identity another way before re-enrolment.
- The service's memory kept private: no swap, core dumps off and no ptrace access (see [OPERATIONS.md](OPERATIONS.md#deploy)).
- A KMS trusted with the cell indices and not logging request contents, until issue #46 is resolved.

## Not addressed

- **Shoulder surfing and recording.** Anyone who sees the taps learns the sequence, as with a PIN.
- **Smudge marks** on a touchscreen may hint at tapped points.
- **A compromised client or device.** Malware that reads the taps reads the secret.
- **Side channels beyond the constant-time comparison** have not been analysed.

## Reporting

Anything that breaks a row in "What the design does about it" is a vulnerability. Report it privately: see [SECURITY.md](../SECURITY.md).
