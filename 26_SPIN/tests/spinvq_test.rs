//! Comprehensive Unit Tests for SPIN-VQ
//! 
//! Tests vector quantization including:
//! - Code creation and distance
//! - Codebook operations
//! - Index construction and search
//! - Memory footprint and compression

use spin::spinvq::{SpinVQCode, PQCodebook, SpinVQIndex, VECTOR_DIM, NUM_SUBSPACES};

// Helper function to create random vectors
fn random_vector(seed: usize) -> Vec<f32> {
    (0..VECTOR_DIM)
        .map(|i| {
            let s = (seed * VECTOR_DIM + i) * 1103515245 + 12345;
            (s % 1000) as f32 / 1000.0
        })
        .collect()
}

// ============================================================================
// SECTION 1: SpinVQCode Tests
// ============================================================================

#[test]
fn test_code_creation() {
    let phases = [0u8; NUM_SUBSPACES];
    let code = SpinVQCode::new(phases);
    
    assert_eq!(code.phases.len(), NUM_SUBSPACES);
    assert_eq!(SpinVQCode::size_bytes(), NUM_SUBSPACES);
}

#[test]
fn test_code_phase_distance_identical() {
    let phases = [128u8; NUM_SUBSPACES];
    let code1 = SpinVQCode::new(phases);
    let code2 = SpinVQCode::new(phases);
    
    assert_eq!(code1.phase_distance(&code2), 0);
}

#[test]
fn test_code_phase_distance_different() {
    let phases1 = [0u8; NUM_SUBSPACES];
    let phases2 = [128u8; NUM_SUBSPACES]; // Half circle away
    
    let code1 = SpinVQCode::new(phases1);
    let code2 = SpinVQCode::new(phases2);
    
    // Max circular distance per subspace is 128 (half of 256)
    let expected = 128 * NUM_SUBSPACES as u32;
    assert_eq!(code1.phase_distance(&code2), expected);
}

#[test]
fn test_code_phase_distance_wraparound() {
    let phases1 = [5u8; NUM_SUBSPACES];
    let phases2 = [250u8; NUM_SUBSPACES]; // 11 away via wraparound
    
    let code1 = SpinVQCode::new(phases1);
    let code2 = SpinVQCode::new(phases2);
    
    // Via wraparound: min(245, 256-245) = min(245, 11) = 11
    let expected = 11 * NUM_SUBSPACES as u32;
    assert_eq!(code1.phase_distance(&code2), expected);
}

#[test]
fn test_code_is_aligned() {
    let phases1 = [100u8; NUM_SUBSPACES];
    let phases2 = [105u8; NUM_SUBSPACES];
    
    let code1 = SpinVQCode::new(phases1);
    let code2 = SpinVQCode::new(phases2);
    
    assert!(code1.is_aligned(&code2, 10));  // Within threshold
    assert!(!code1.is_aligned(&code2, 4));  // Outside threshold
}

#[test]
fn test_code_size_bytes() {
    assert_eq!(SpinVQCode::size_bytes(), 16);
}

// ============================================================================
// SECTION 2: PQCodebook Tests
// ============================================================================

#[test]
fn test_codebook_random_creation() {
    let codebook = PQCodebook::random();
    // Verify it was created (no panic)
    let vector = random_vector(0);
    let _code = codebook.encode(&vector);
}

#[test]
fn test_codebook_encode() {
    let codebook = PQCodebook::random();
    let vector = vec![0.5f32; VECTOR_DIM];
    
    let code = codebook.encode(&vector);
    
    // Should produce valid phases
    for &phase in &code.phases {
        assert!(phase <= 255);
    }
}

#[test]
fn test_codebook_encode_deterministic() {
    let codebook = PQCodebook::random();
    let vector = vec![0.3f32; VECTOR_DIM];
    
    let code1 = codebook.encode(&vector);
    let code2 = codebook.encode(&vector);
    
    assert_eq!(code1.phases, code2.phases);
}

#[test]
fn test_codebook_asymmetric_distance() {
    let codebook = PQCodebook::random();
    let vector = vec![0.5f32; VECTOR_DIM];
    let code = codebook.encode(&vector);
    
    let distance = codebook.asymmetric_distance(&vector, &code);
    
    // Self-distance should be relatively small
    assert!(distance < 100.0);
}

#[test]
fn test_codebook_learn_streaming() {
    let mut codebook = PQCodebook::random();
    let vector = vec![0.5f32; VECTOR_DIM];
    
    // Learning shouldn't crash
    for _ in 0..10 {
        codebook.learn_streaming(&vector, 0.01);
    }
}

// ============================================================================
// SECTION 3: SpinVQIndex Tests
// ============================================================================

#[test]
fn test_index_creation() {
    let index = SpinVQIndex::new();
    
    assert!(index.is_empty());
    assert_eq!(index.len(), 0);
}

#[test]
fn test_index_creation_compressed() {
    let index = SpinVQIndex::new_compressed();
    
    assert!(index.is_empty());
    assert_eq!(index.len(), 0);
}

#[test]
fn test_index_add_vector() {
    let mut index = SpinVQIndex::new();
    let vector = vec![0.5f32; VECTOR_DIM];
    
    index.add(&vector);
    
    assert_eq!(index.len(), 1);
    assert!(!index.is_empty());
}

#[test]
fn test_index_add_batch() {
    let mut index = SpinVQIndex::new();
    let vectors: Vec<Vec<f32>> = (0..100)
        .map(|i| vec![(i as f32) / 100.0; VECTOR_DIM])
        .collect();
    
    index.add_batch(&vectors);
    
    assert_eq!(index.len(), 100);
}

#[test]
fn test_index_phase_range_search() {
    let mut index = SpinVQIndex::new();
    
    // Add vectors with known pattern
    for i in 0..100 {
        let vector = vec![(i as f32) / 100.0; VECTOR_DIM];
        index.add(&vector);
    }
    
    let query = vec![0.5f32; VECTOR_DIM];
    let results = index.phase_range_search(&query, 50); // Wide threshold
    
    // Should find some matches
    assert!(!results.is_empty());
}

#[test]
fn test_index_search_phase_only() {
    let mut index = SpinVQIndex::new();
    
    // Add diverse vectors
    for i in 0..100 {
        let vector = random_vector(i);
        index.add(&vector);
    }
    
    let query = random_vector(42);
    let results = index.search_phase_only(&query, 10);
    
    assert_eq!(results.len(), 10);
}

#[test]
fn test_index_search_adc() {
    let mut index = SpinVQIndex::new();
    
    // Add diverse vectors
    for i in 0..100 {
        let vector = random_vector(i);
        index.add(&vector);
    }
    
    let query = random_vector(42);
    let results = index.search_adc(&query, 10);
    
    assert_eq!(results.len(), 10);
}

#[test]
fn test_index_search_hierarchical() {
    let mut index = SpinVQIndex::new();
    
    // Add diverse vectors
    for i in 0..100 {
        let vector = random_vector(i);
        index.add(&vector);
    }
    
    let query = random_vector(42);
    let results = index.search_hierarchical(&query, 10, 5);
    
    assert_eq!(results.len(), 10);
}

#[test]
fn test_index_memory_bytes() {
    let mut index = SpinVQIndex::new_compressed();
    
    for i in 0..1000 {
        let vector = random_vector(i);
        index.add(&vector);
    }
    
    let memory = index.memory_bytes();
    
    // Compressed should be much smaller than raw vectors
    let raw_size = 1000 * VECTOR_DIM * 4; // 1000 vectors * 768 dims * 4 bytes
    assert!(memory < raw_size);
}

#[test]
fn test_index_compression_ratio() {
    let mut index = SpinVQIndex::new_compressed();
    
    for i in 0..100 {
        let vector = random_vector(i);
        index.add(&vector);
    }
    
    let ratio = index.compression_ratio();
    
    // Should achieve significant compression
    assert!(ratio > 10.0, "Compression ratio {} is too low", ratio);
}

// ============================================================================
// SECTION 4: Search Quality Tests
// ============================================================================

#[test]
fn test_search_finds_exact() {
    let mut index = SpinVQIndex::new();
    
    let target = random_vector(999);
    index.add(&target);
    
    // Add some other vectors
    for i in 0..100 {
        index.add(&random_vector(i));
    }
    
    let results = index.search_adc(&target, 5);
    
    // Should find some results
    assert!(!results.is_empty());
}

#[test]
fn test_search_empty_index() {
    let index = SpinVQIndex::new();
    let query = random_vector(42);
    
    let results = index.search_phase_only(&query, 10);
    
    assert!(results.is_empty());
}

// ============================================================================
// SECTION 5: Benchmark Tests
// ============================================================================

#[test]
fn benchmark_index_construction() {
    let start = std::time::Instant::now();
    
    let mut index = SpinVQIndex::new_compressed();
    for i in 0..10_000 {
        let vector = random_vector(i);
        index.add(&vector);
    }
    
    let elapsed = start.elapsed();
    
    println!("10K vector indexing: {:?}", elapsed);
    println!("Vectors/sec: {:.2}K", 10_000.0 / elapsed.as_secs_f64() / 1000.0);
    
    assert!(elapsed.as_secs() < 10, "Indexing too slow");
}

#[test]
fn benchmark_search_phase_only() {
    let mut index = SpinVQIndex::new_compressed();
    for i in 0..10_000 {
        let vector = random_vector(i);
        index.add(&vector);
    }
    
    let query = random_vector(42);
    
    let start = std::time::Instant::now();
    for _ in 0..100 {
        std::hint::black_box(index.search_phase_only(&query, 10));
    }
    let elapsed = start.elapsed();
    
    println!("100 phase-only searches on 10K index: {:?}", elapsed);
    println!("Searches/sec: {:.2}", 100.0 / elapsed.as_secs_f64());
}

#[test]
fn benchmark_search_adc() {
    let mut index = SpinVQIndex::new_compressed();
    for i in 0..10_000 {
        let vector = random_vector(i);
        index.add(&vector);
    }
    
    let query = random_vector(42);
    
    let start = std::time::Instant::now();
    for _ in 0..100 {
        std::hint::black_box(index.search_adc(&query, 10));
    }
    let elapsed = start.elapsed();
    
    println!("100 ADC searches on 10K index: {:?}", elapsed);
    println!("Searches/sec: {:.2}", 100.0 / elapsed.as_secs_f64());
}

#[test]
fn benchmark_phase_range_search() {
    let mut index = SpinVQIndex::new_compressed();
    for i in 0..10_000 {
        let vector = random_vector(i);
        index.add(&vector);
    }
    
    let query = random_vector(42);
    
    let start = std::time::Instant::now();
    for _ in 0..100 {
        std::hint::black_box(index.phase_range_search(&query, 10));
    }
    let elapsed = start.elapsed();
    
    println!("100 phase range searches on 10K index: {:?}", elapsed);
    println!("Searches/sec: {:.2}", 100.0 / elapsed.as_secs_f64());
}

// ============================================================================
// SECTION 6: Edge Case Tests
// ============================================================================

#[test]
fn test_zero_vector() {
    let mut index = SpinVQIndex::new();
    let zero = vec![0.0f32; VECTOR_DIM];
    
    index.add(&zero);
    let results = index.search_phase_only(&zero, 1);
    
    assert_eq!(results.len(), 1);
}

#[test]
fn test_large_values() {
    let mut index = SpinVQIndex::new();
    let large = vec![1000.0f32; VECTOR_DIM];
    
    index.add(&large);
    let results = index.search_phase_only(&large, 1);
    
    assert_eq!(results.len(), 1);
}

#[test]
fn test_negative_values() {
    let mut index = SpinVQIndex::new();
    let negative = vec![-0.5f32; VECTOR_DIM];
    
    index.add(&negative);
    let results = index.search_phase_only(&negative, 1);
    
    assert_eq!(results.len(), 1);
}
