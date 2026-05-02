use anyhow::Result;
use zstd;

pub fn compress_ops(data: &[u8]) -> Result<Vec<u8>> {
    let compressed = zstd::encode_all(data, 3)?;
    Ok(compressed)
}

pub fn decompress_ops(data: &[u8]) -> Result<Vec<u8>> {
    let decompressed = zstd::decode_all(data)?;
    Ok(decompressed)
}
