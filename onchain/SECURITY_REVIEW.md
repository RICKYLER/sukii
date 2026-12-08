# Suki On-Chain Audit — Security Review

**Review type:** Design and scaffold review  
**Scope:** `onchain/` Solana program, MariaDB audit/outbox schema, and proposed backend integration  
**Status:** Preliminary — not a production approval or a full review of the existing Suki application

## Executive assessment

The hybrid model is appropriate for Suki if MariaDB remains authoritative for business operations and Solana is used only as an independent commitment registry. The checked-in Anchor program is intentionally narrow: it registers sequential Merkle roots and does not process payments, balances, orders, or personal data.

The design is not production-ready until the backend outbox worker, canonical event encoding, commitment generation, Merkle proof implementation, RPC confirmation logic, key management, and integration tests are implemented and reviewed.

## Code of Conduct review

Read `CODE_OF_CONDUCT.md` on the repository's `main` branch before preparing this work.

The implementation and review process should follow its commitments:
- Give constructive, respectful technical feedback.
- Avoid personal attacks or derogatory comments.
- Protect private information, including customer and contributor data.
- Explain moderation and technical decisions clearly and fairly.
- Keep sensitive security reports confidential to the extent reasonably possible.

No customer personal data or private payment evidence belongs in public on-chain records, source fixtures, logs, or issue reports.

## Findings and required controls

### Critical — No backend event pipeline is implemented by this scaffold

The program alone cannot provide end-to-end audit guarantees. Business transitions must insert audit events and outbox rows in the same database transaction as the business write.

**Required:** integrate all supported state transitions; add rollback, duplicate-request, concurrent-worker, and restart tests. Do not claim all business events are anchored until coverage is demonstrated.

### High — Event truth is not established by a commitment

A commitment proves only that a specific representation was anchored. It cannot prove that a GCash payment occurred or that an admin's decision was correct.

**Required:** anchor only after the existing authorization and payment-reconciliation rules succeed. Preserve evidence and reconciliation metadata off-chain under existing access controls.

### High — Nonce and canonicalization are security-critical

Ordinary JSON serialization can vary in key ordering, number formatting, and representation. A predictable or exposed nonce can make low-entropy event fields guessable.

**Required:** define a versioned canonical byte format; use a cryptographically secure 32-byte nonce; protect nonce material; domain-separate event, leaf, and internal-node hashes; test cross-version verification. Never use a plain hash of predictable personal data.

### High — Signer compromise can publish false commitments

The Solana authority can submit a false root even though it cannot rewrite finalized historical batches.

**Required:** isolate the signing key from the API and mobile app; restrict its use to batch submission; monitor every signature; document rotation and incident recovery. Protect the program upgrade authority separately.

### High — Submission retries can create inconsistent logical history

RPC timeouts can occur after a transaction was accepted. Blind retries can create confusing duplicate submissions or sequence conflicts.

**Required:** persist stable batch IDs and sequence numbers before submission; query chain state after ambiguous outcomes; make the program reject duplicate sequence/identity; only advance the database state after verifying the on-chain record.

### High — Finality must be verified, not assumed

A successful RPC send response is not proof of finalization.

**Required:** poll at `finalized` commitment; verify the expected program ID, PDA, batch sequence, root, and application ID before marking the batch finalized.

### Medium — Program authority and initialization need operational protection

The first registry initializer is now restricted by an on-chain address constraint to the reviewed `INITIAL_AUTHORITY` public key in `programs/suki-audit/src/lib.rs`. A random signer cannot claim an uninitialized deterministic registry PDA. The initializer becomes the initial submitter authority; subsequent rotation is permitted only through `rotate_authority` signed by the current registry authority.

**Required:** keep the initializer private key out of source control, mobile clients, and API logs; use a dedicated signer; audit every authority rotation; separately secure and verify the program upgrade authority. A source-level allowlist does not prove that a deployed program or live cluster uses the reviewed code.

### Medium — Database immutability is not enforced by blockchain alone

A privileged database operator can delete or alter unanchored event data. Anchoring can reveal mismatch but cannot recover deleted payloads or nonces.

**Required:** restrict database permissions, append-only audit writes, encrypted backups, backup restoration tests, and reconciliation that detects missing or altered events.

### Medium — Privacy leakage through metadata

Even hashes and public batch timing/counts can reveal activity patterns. Public identifiers must not be derived from order IDs, phone numbers, GCash references, or customer identities.

**Required:** use random opaque batch IDs and salted commitments; do not publish customer identifiers or raw event payloads. Review batch cadence and event counts for metadata leakage.

### Medium — Denial of service and fee abuse

Unbounded batching, retry loops, or an exposed signer can waste RPC capacity and SOL.

**Required:** bounded worker concurrency, bounded batch size, exponential backoff with jitter, fee budgets, alerts, and an emergency pause for submissions that does not disable Suki checkout.

## Program-specific review checklist

- [ ] Program ID replaced with generated deployment keypair address.
- [ ] Anchor build and Rust program tests pass with pinned compatible tool versions.
- [ ] Unauthorized registry initialization is rejected by the fixed initializer address constraint.
- [ ] An existing registry PDA cannot be initialized again.
- [ ] Authority rotation rejects non-authorities and succeeds for the current authority.
- [ ] Wrong sequence rejected.
- [ ] Wrong previous root rejected.
- [ ] Duplicate batch PDA rejected.
- [ ] Zero root and invalid event count rejected.
- [ ] Application ID and schema version validated.
- [ ] Upgrade authority secured and documented.
- [ ] Devnet deployment independently inspected before mainnet.

## Backend and database review checklist

- [ ] Audit event and outbox row commit atomically with each business transition.
- [ ] Event creation is idempotent.
- [ ] Outbox claiming is safe with multiple workers.
- [ ] Worker crashes do not lose or double-process logical events.
- [ ] Canonical serialization is deterministic and versioned.
- [ ] Nonces are generated securely and stored with appropriate protection.
- [ ] Merkle leaf/node hashing is domain-separated.
- [ ] Inclusion proofs reject malformed paths and wrong roots.
- [ ] RPC ambiguity and blockhash expiry are handled safely.
- [ ] Only verified finalized batches become anchored.
- [ ] Personal data and secrets are absent from on-chain data and logs.
- [ ] Database restore and chain reconciliation are tested.
- [ ] Existing Suki authorization, financial integrity, and privacy controls remain enforced.

## Validation status

The source change and regression tests are prepared on a feature branch. Build/test results must be confirmed by CI before merge. No Devnet deployment, Mainnet deployment, or live security test is claimed by this document.

## Review conclusion

**Recommendation: proceed on a feature branch; do not merge or deploy to Mainnet yet.**

The registry initializer restriction is a focused remediation for the first-initialization takeover finding. The larger on-chain audit pipeline and deployment-specific controls remain separate production-readiness work.
