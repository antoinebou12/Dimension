//! Merkle trees: one hash for a whole list, and short proofs that something is in it.
//!
//! Hash the entries in pairs, then the results in pairs, until one hash is left, the root. If any
//! entry changes, the root changes too. To prove that an entry is in the list, it is enough to show
//! the other half of each pair on the way up. That is one hash for each doubling of the list: 20 for a
//! million entries. The rules here are the ones of Bitcoin: every hash is SHA-256 twice, and in a
//! row with an odd length, the last hash is paired with itself.
//!
//! Merkle, *A Digital Signature Based on a Conventional Encryption Function*, 1987.

use super::sha256::{Sha256, digest};

/// The 32 bytes of a hash.
pub type Hash = [u8; 32];

/// SHA-256 of SHA-256, which Bitcoin uses for blocks and transactions.
#[must_use]
pub fn double_sha256(data: &[u8]) -> Hash {
    digest(&digest(data))
}

/// The hash above two others. Their order matters.
#[must_use]
pub fn parent(left: &Hash, right: &Hash) -> Hash {
    let mut hash = Sha256::new();
    hash.update(left);
    hash.update(right);
    digest(&hash.finalize())
}

/// The next row of the tree. The last hash of an odd row is used twice.
#[must_use]
pub fn row_above(row: &[Hash]) -> Vec<Hash> {
    row.chunks(2)
        .map(|pair| parent(&pair[0], pair.last().unwrap_or(&pair[0])))
        .collect()
}

/// The root of a list of hashes, or `None` if the list is empty.
///
/// # Examples
///
/// ```
/// use algorithms::distributed::merkle::{double_sha256, prove, root, verify};
///
/// let entries = ["one", "two", "three"].map(|text| double_sha256(text.as_bytes()));
/// let root = root(&entries).unwrap();
///
/// // The proof for “three” has two hashes, one for each row below the root.
/// let proof = prove(&entries, 2).unwrap();
/// assert_eq!(proof.len(), 2);
/// assert!(verify(&root, &entries[2], 2, &proof));
/// assert!(!verify(&root, &double_sha256(b"four"), 2, &proof));
/// ```
#[must_use]
pub fn root(entries: &[Hash]) -> Option<Hash> {
    let mut row = entries.to_vec();
    while row.len() > 1 {
        row = row_above(&row);
    }
    row.pop()
}

/// The other half of each pair from an entry up to the root, or `None` if there is no such entry.
#[must_use]
pub fn prove(entries: &[Hash], index: usize) -> Option<Vec<Hash>> {
    entries.get(index)?;
    let mut row = entries.to_vec();
    let mut place = index;
    let mut proof = Vec::new();
    while row.len() > 1 {
        // The last entry of an odd row has no partner except itself.
        proof.push(*row.get(place ^ 1).unwrap_or(&row[place]));
        row = row_above(&row);
        place /= 2;
    }
    Some(proof)
}

/// Whether the proof leads from this entry to the root. Nobody needs the list for this.
#[must_use]
pub fn verify(root: &Hash, entry: &Hash, index: usize, proof: &[Hash]) -> bool {
    let mut hash = *entry;
    let mut place = index;
    for other in proof {
        hash = if place.is_multiple_of(2) {
            parent(&hash, other)
        } else {
            parent(other, &hash)
        };
        place /= 2;
    }
    // Anything left in `place` would mean that the tree has more rows than the proof.
    place == 0 && hash == *root
}

/// Whether two hashes of a pair are equal, on any row.
///
/// Using the last hash twice has a trap: the lists `a b c` and `a b c c` have the same root. A block
/// with the second list is wrong, but it looks like the right block with the first one. So a
/// program must not remember “the block with this root is wrong” if this function returns true. That
/// was a real error in Bitcoin (CVE-2012-2459).
#[must_use]
pub fn has_equal_pair(entries: &[Hash]) -> bool {
    let mut row = entries.to_vec();
    while row.len() > 1 {
        if row.as_chunks::<2>().0.iter().any(|[a, b]| a == b) {
            return true;
        }
        row = row_above(&row);
    }
    false
}
