use sha2::{Digest, Sha256};

const EVENT_DOMAIN: &[u8] = b"SUKI_EVENT_V1";
const LEAF_DOMAIN: &[u8] = b"SUKI_MERKLE_LEAF_V1";
const NODE_DOMAIN: &[u8] = b"SUKI_MERKLE_NODE_V1";
const CANONICAL_EVENT_HEADER: &[u8] = b"SUKI_CANONICAL_EVENT_V1";

pub type Hash = [u8; 32];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditError {
    EmptyBatch,
    InvalidProof,
    FieldTooLarge,
}

/// Fields are encoded in a fixed order using big-endian integers and
/// length-prefixed UTF-8/byte strings. The payload must already be canonical.
pub struct CanonicalEvent<'a> {
    pub event_id: [u8; 16],
    pub aggregate_type: &'a str,
    pub aggregate_id: [u8; 16],
    pub aggregate_sequence: u64,
    pub event_type: &'a str,
    pub schema_version: u16,
    pub occurred_at_micros: i64,
    pub actor_type: &'a str,
    pub actor_id: Option<[u8; 16]>,
    pub canonical_payload: &'a [u8],
}

fn append_field(output: &mut Vec<u8>, value: &[u8]) -> Result<(), AuditError> {
    let length = u32::try_from(value.len()).map_err(|_| AuditError::FieldTooLarge)?;
    output.extend_from_slice(&length.to_be_bytes());
    output.extend_from_slice(value);
    Ok(())
}

pub fn canonical_event_bytes(event: &CanonicalEvent<'_>) -> Result<Vec<u8>, AuditError> {
    let mut output = Vec::new();
    output.extend_from_slice(CANONICAL_EVENT_HEADER);
    output.extend_from_slice(&event.event_id);
    append_field(&mut output, event.aggregate_type.as_bytes())?;
    output.extend_from_slice(&event.aggregate_id);
    output.extend_from_slice(&event.aggregate_sequence.to_be_bytes());
    append_field(&mut output, event.event_type.as_bytes())?;
    output.extend_from_slice(&event.schema_version.to_be_bytes());
    output.extend_from_slice(&event.occurred_at_micros.to_be_bytes());
    append_field(&mut output, event.actor_type.as_bytes())?;

    match event.actor_id {
        Some(actor_id) => {
            output.push(1);
            output.extend_from_slice(&actor_id);
        }
        None => output.push(0),
    }

    append_field(&mut output, event.canonical_payload)?;
    Ok(output)
}

pub fn sha256(bytes: &[u8]) -> Hash {
    Sha256::digest(bytes).into()
}

/// Commits to canonical event bytes using a secret 32-byte nonce.
/// Generate the nonce with an OS-backed cryptographically secure RNG.
pub fn event_commitment(canonical_event: &[u8], nonce: &[u8; 32]) -> Hash {
    let event_hash = sha256(canonical_event);
    let mut hasher = Sha256::new();
    hasher.update(EVENT_DOMAIN);
    hasher.update(event_hash);
    hasher.update(nonce);
    hasher.finalize().into()
}

pub fn merkle_leaf(commitment: &Hash) -> Hash {
    let mut hasher = Sha256::new();
    hasher.update(LEAF_DOMAIN);
    hasher.update(commitment);
    hasher.finalize().into()
}

pub fn merkle_parent(left: &Hash, right: &Hash) -> Hash {
    let mut hasher = Sha256::new();
    hasher.update(NODE_DOMAIN);
    hasher.update(left);
    hasher.update(right);
    hasher.finalize().into()
}

/// Odd-width levels duplicate the final node. This is part of the v1 format.
pub fn merkle_root(commitments: &[Hash]) -> Result<Hash, AuditError> {
    if commitments.is_empty() {
        return Err(AuditError::EmptyBatch);
    }

    let mut level: Vec<Hash> = commitments.iter().map(merkle_leaf).collect();
    while level.len() > 1 {
        let mut next = Vec::with_capacity(level.len().div_ceil(2));
        for pair in level.chunks(2) {
            let right = if pair.len() == 2 { pair[1] } else { pair[0] };
            next.push(merkle_parent(&pair[0], &right));
        }
        level = next;
    }

    Ok(level[0])
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProofNode {
    pub sibling: Hash,
    pub sibling_is_left: bool,
}

/// Builds an inclusion proof for the commitment at the given leaf index.
pub fn merkle_proof(commitments: &[Hash], leaf_index: usize) -> Result<Vec<ProofNode>, AuditError> {
    if commitments.is_empty() || leaf_index >= commitments.len() {
        return Err(AuditError::InvalidProof);
    }

    let mut level: Vec<Hash> = commitments.iter().map(merkle_leaf).collect();
    let mut index = leaf_index;
    let mut proof = Vec::new();

    while level.len() > 1 {
        let sibling_index = if index.is_multiple_of(2) {
            (index + 1).min(level.len() - 1)
        } else {
            index - 1
        };

        proof.push(ProofNode {
            sibling: level[sibling_index],
            sibling_is_left: sibling_index < index,
        });

        let mut next = Vec::with_capacity(level.len().div_ceil(2));
        for pair in level.chunks(2) {
            let right = if pair.len() == 2 { pair[1] } else { pair[0] };
            next.push(merkle_parent(&pair[0], &right));
        }

        index /= 2;
        level = next;
    }

    Ok(proof)
}

pub fn verify_merkle_proof(commitment: &Hash, proof: &[ProofNode], expected_root: &Hash) -> bool {
    let mut current = merkle_leaf(commitment);

    for node in proof {
        current = if node.sibling_is_left {
            merkle_parent(&node.sibling, &current)
        } else {
            merkle_parent(&current, &node.sibling)
        };
    }

    current == *expected_root
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commitment(value: u8) -> Hash {
        event_commitment(&[value], &[value; 32])
    }

    fn sample_event<'a>(payload: &'a [u8]) -> CanonicalEvent<'a> {
        CanonicalEvent {
            event_id: [1; 16],
            aggregate_type: "order",
            aggregate_id: [2; 16],
            aggregate_sequence: 3,
            event_type: "payment_verified",
            schema_version: 1,
            occurred_at_micros: 1_798_000_000_000_000,
            actor_type: "admin",
            actor_id: Some([4; 16]),
            canonical_payload: payload,
        }
    }

    #[test]
    fn canonical_encoding_is_deterministic_and_versioned() -> Result<(), AuditError> {
        let first = canonical_event_bytes(&sample_event(b"amount=50000"))?;
        let second = canonical_event_bytes(&sample_event(b"amount=50000"))?;
        assert_eq!(first, second);
        assert!(first.starts_with(CANONICAL_EVENT_HEADER));
        Ok(())
    }

    #[test]
    fn canonical_encoding_changes_when_payload_changes() -> Result<(), AuditError> {
        let first = canonical_event_bytes(&sample_event(b"amount=50000"))?;
        let second = canonical_event_bytes(&sample_event(b"amount=50001"))?;
        assert_ne!(first, second);
        Ok(())
    }

    #[test]
    fn commitment_changes_when_nonce_or_event_changes() {
        assert_ne!(
            event_commitment(b"payment verified", &[1; 32]),
            event_commitment(b"payment verified", &[2; 32])
        );
        assert_ne!(
            event_commitment(b"payment verified", &[1; 32]),
            event_commitment(b"refund processed", &[1; 32])
        );
    }

    #[test]
    fn rejects_empty_batch() {
        assert_eq!(merkle_root(&[]), Err(AuditError::EmptyBatch));
    }

    #[test]
    fn verifies_every_leaf_for_even_and_odd_batches() -> Result<(), AuditError> {
        for count in 1..=9 {
            let commitments: Vec<Hash> = (0..count).map(commitment).collect();
            let root = merkle_root(&commitments)?;

            for (index, item) in commitments.iter().enumerate() {
                let proof = merkle_proof(&commitments, index)?;
                assert!(
                    verify_merkle_proof(item, &proof, &root),
                    "proof failed at index {index} in batch of {count}"
                );
            }
        }

        Ok(())
    }

    #[test]
    fn rejects_wrong_leaf_and_wrong_root() -> Result<(), AuditError> {
        let commitments = [commitment(1), commitment(2), commitment(3)];
        let root = merkle_root(&commitments)?;
        let proof = merkle_proof(&commitments, 0)?;

        assert!(!verify_merkle_proof(&commitment(9), &proof, &root));
        assert!(!verify_merkle_proof(
            &commitments[0],
            &proof,
            &commitment(8)
        ));

        Ok(())
    }

    #[test]
    fn rejects_out_of_range_leaf() {
        assert_eq!(
            merkle_proof(&[commitment(1)], 1),
            Err(AuditError::InvalidProof)
        );
    }
}
