/**
 * Type declarations for @noble/post-quantum
 * Corrected types for actual runtime API
 */

declare module '@noble/post-quantum/ml-kem' {
    interface KEMKeys {
        publicKey: Uint8Array;
        secretKey: Uint8Array;
    }

    interface EncapsulateResult {
        cipherText: Uint8Array;
        sharedSecret: Uint8Array;
    }

    interface MLKEM {
        keygen(): KEMKeys;
        encapsulate(publicKey: Uint8Array): EncapsulateResult;
        decapsulate(cipherText: Uint8Array, secretKey: Uint8Array): Uint8Array;
    }

    export const ml_kem512: MLKEM;
    export const ml_kem768: MLKEM;
    export const ml_kem1024: MLKEM;
}

declare module '@noble/post-quantum/ml-dsa' {
    interface DSAKeys {
        publicKey: Uint8Array;
        secretKey: Uint8Array;
    }

    interface MLDSA {
        keygen(): DSAKeys;
        sign(secretKey: Uint8Array, message: Uint8Array): Uint8Array;
        verify(publicKey: Uint8Array, message: Uint8Array, signature: Uint8Array): boolean;
    }

    export const ml_dsa44: MLDSA;
    export const ml_dsa65: MLDSA;
    export const ml_dsa87: MLDSA;
}
