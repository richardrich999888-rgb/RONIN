import { Request, Response, NextFunction } from 'express';
import * as crypto from 'crypto';

/**
 * Middleware that enforces Protocol-Level Economic Friction (PoW).
 * It requires the client to submit a valid SHA256 partial-collision proof
 * for the media payload they are uploading.
 */
export function createFrictionMiddleware() {
  return async (req: Request, res: Response, next: NextFunction) => {
    try {
      const nonceHeader = req.headers['x-friction-nonce'] as string;
      const proofHeader = req.headers['x-friction-proof'] as string;
      const mediaPayload = req.body.contentPayload;

      if (!nonceHeader || !proofHeader || !mediaPayload) {
        return res.status(402).json({
          error: 'Payment Required (Computational Friction)',
          message: 'Missing requirement friction proof (X-Friction-Nonce, X-Friction-Proof). Bot prevention active.'
        });
      }

      // 1. Calculate required difficulty based on payload size
      // Mirrors calculation in prism-core/src/friction.rs
      const payloadSize = Buffer.byteLength(JSON.stringify(mediaPayload));
      const threatLevel = 0; // Default threat level, could be dynamic (from Redis/Security monitor)
      const difficulty = calculateDifficulty(payloadSize, threatLevel);

      // 2. Verify proof
      const mediaHash = crypto.createHash('sha256').update(JSON.stringify(mediaPayload)).digest();
      const isValid = verifyPoW(mediaHash, nonceHeader, proofHeader, difficulty);

      if (!isValid) {
        return res.status(429).json({
          error: 'Too Many Requests',
          message: 'Invalid friction proof. Insufficient computational work for payload of this size.'
        });
      }

      // Proof is valid, proceed to signature engine
      next();
    } catch (error) {
      console.error('Friction verification error:', error);
      res.status(500).json({ error: 'Internal Error during friction verification' });
    }
  };
}

function calculateDifficulty(sizeBytes: number, threatLevel: number): number {
  const baseDifficulty = 10;
  const sizeFactor = sizeBytes > 1024 ? Math.floor(Math.log2(sizeBytes) / 2) : 0;
  const threatFactor = threatLevel * 2;
  return baseDifficulty + sizeFactor + threatFactor;
}

function verifyPoW(mediaHash: Buffer, nonceStr: string, proofHex: string, difficulty: number): boolean {
  try {
    const nonce = BigInt(nonceStr);
    const nonceBuffer = Buffer.alloc(8);
    nonceBuffer.writeBigUInt64BE(nonce);

    const hasher = crypto.createHash('sha256');
    hasher.update(mediaHash);
    hasher.update(nonceBuffer);
    const result = hasher.digest();

    if (result.toString('hex') !== proofHex.toLowerCase()) {
      return false;
    }

    // Check leading zeros
    const fullBytes = Math.floor(difficulty / 8);
    const remainingBits = difficulty % 8;

    for (let i = 0; i < fullBytes; i++) {
        if (result[i] !== 0) return false;
    }

    if (remainingBits > 0) {
        const mask = 0xFF << (8 - remainingBits);
        if ((result[fullBytes] & mask) !== 0) return false;
    }

    return true;
  } catch (e) {
    return false;
  }
}
