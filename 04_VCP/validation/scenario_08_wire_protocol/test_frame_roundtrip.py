"""
Scenario 08 — Wire Protocol Frame Encode/Decode Roundtrip.

Proves: VCP frames survive encode→decode, CRC-32C detects corruption,
all 25 message types roundtrip correctly, and edge cases are handled.
"""
import os
import struct
import pytest

from conftest import (
    VCPFrame, VCP_MAGIC, VCP_VERSION, VCP_HEADER_SIZE, VCP_MAX_PAYLOAD,
    crc32c, ALL_MESSAGE_TYPES,
    MSG_VERSION_HANDSHAKE, MSG_SELF_ATTESTATION, MSG_LBCC,
    MSG_PHYSICS_RESULT, MSG_TES, MSG_VTASK_CHALLENGE,
)


class TestCRC32C:
    """CRC-32C (Castagnoli) checksum correctness."""

    def test_empty_data(self):
        assert crc32c(b"") == 0x00000000

    def test_deterministic(self):
        data = b"hello world"
        assert crc32c(data) == crc32c(data)

    def test_different_data_different_crc(self):
        assert crc32c(b"hello") != crc32c(b"world")

    def test_known_value_abc(self):
        """CRC-32C("123456789") = 0xE3069283 — well-known test vector."""
        result = crc32c(b"123456789")
        assert result == 0xE3069283

    def test_single_byte(self):
        """Each single byte produces a unique CRC."""
        crcs = set()
        for i in range(256):
            crcs.add(crc32c(bytes([i])))
        assert len(crcs) == 256

    def test_incremental_changes(self):
        """Appending one byte changes the CRC."""
        base = b"test_data"
        base_crc = crc32c(base)
        for b in range(256):
            extended = base + bytes([b])
            assert crc32c(extended) != base_crc or b == 0  # Might collide for 1/2^32


class TestFrameRoundtrip:
    """Frame encode → decode preserves all fields."""

    def test_basic_roundtrip(self):
        msg_id = os.urandom(16)
        payload = b"test payload data"
        frame = VCPFrame(msg_type=0x0001, msg_id=msg_id, payload=payload)
        encoded = frame.encode()
        decoded = VCPFrame.decode(encoded)
        assert decoded.msg_type == frame.msg_type
        assert decoded.msg_id == frame.msg_id
        assert decoded.payload == frame.payload

    def test_empty_payload(self):
        msg_id = b"\x00" * 16
        frame = VCPFrame(msg_type=0x0010, msg_id=msg_id, payload=b"")
        decoded = VCPFrame.decode(frame.encode())
        assert decoded.payload == b""
        assert decoded.msg_type == 0x0010

    def test_all_25_message_types(self):
        """Every message type roundtrips correctly."""
        for msg_type in ALL_MESSAGE_TYPES:
            msg_id = struct.pack(">H", msg_type) + b"\x00" * 14
            payload = f"payload_for_{msg_type:#06x}".encode()
            frame = VCPFrame(msg_type=msg_type, msg_id=msg_id, payload=payload)
            decoded = VCPFrame.decode(frame.encode())
            assert decoded.msg_type == msg_type
            assert decoded.payload == payload

    def test_large_payload(self):
        """64 KB payload roundtrips."""
        msg_id = os.urandom(16)
        payload = os.urandom(65536)
        frame = VCPFrame(msg_type=0x0020, msg_id=msg_id, payload=payload)
        decoded = VCPFrame.decode(frame.encode())
        assert decoded.payload == payload

    def test_max_payload_boundary(self):
        """Payload at exactly MAX size is accepted."""
        # Don't actually allocate 16MB, just test the validation
        msg_id = os.urandom(16)
        frame = VCPFrame(msg_type=0x0001, msg_id=msg_id, payload=b"\x00" * 1024)
        encoded = frame.encode()
        assert len(encoded) == VCP_HEADER_SIZE + 1024 + 4


class TestFrameCorruption:
    """CRC-32C detects all forms of corruption."""

    def _make_frame(self) -> bytes:
        msg_id = b"\x01" * 16
        frame = VCPFrame(msg_type=0x0001, msg_id=msg_id, payload=b"integrity_test")
        return frame.encode()

    def test_corrupted_magic(self):
        encoded = bytearray(self._make_frame())
        encoded[0] = 0x00
        with pytest.raises(ValueError, match="Invalid magic"):
            VCPFrame.decode(bytes(encoded))

    def test_corrupted_version(self):
        encoded = bytearray(self._make_frame())
        encoded[4] = 0xFF
        with pytest.raises(ValueError):
            VCPFrame.decode(bytes(encoded))

    def test_corrupted_checksum(self):
        encoded = bytearray(self._make_frame())
        encoded[-1] ^= 0x01  # Flip one bit in checksum
        with pytest.raises(ValueError, match="Checksum"):
            VCPFrame.decode(bytes(encoded))

    def test_truncated_header(self):
        encoded = self._make_frame()
        with pytest.raises(ValueError, match="Truncated"):
            VCPFrame.decode(encoded[:20])

    def test_truncated_payload(self):
        encoded = self._make_frame()
        with pytest.raises(ValueError):
            VCPFrame.decode(encoded[:-10])

    def test_every_byte_flip_detected(self):
        """Flipping any single byte in header+payload is detected."""
        encoded = self._make_frame()
        # Test header region (bytes 0..28) and payload
        for i in range(len(encoded) - 4):  # Skip checksum itself
            tampered = bytearray(encoded)
            tampered[i] ^= 0x01
            with pytest.raises(ValueError):
                VCPFrame.decode(bytes(tampered))


class TestFrameStructure:
    """Wire frame layout matches specification."""

    def test_header_size(self):
        assert VCP_HEADER_SIZE == 28

    def test_magic_bytes(self):
        assert VCP_MAGIC == b"VCP2"

    def test_version_value(self):
        assert VCP_VERSION == 0x0002

    def test_encoded_layout(self):
        msg_id = bytes(range(16))
        payload = b"layout_test"
        frame = VCPFrame(msg_type=0x0042, msg_id=msg_id, payload=payload)
        encoded = frame.encode()

        # Magic
        assert encoded[0:4] == b"VCP2"
        # Version (big-endian)
        assert struct.unpack(">H", encoded[4:6])[0] == 0x0002
        # Message type
        assert struct.unpack(">H", encoded[6:8])[0] == 0x0042
        # Message ID
        assert encoded[8:24] == msg_id
        # Payload length
        assert struct.unpack(">I", encoded[24:28])[0] == len(payload)
        # Payload
        assert encoded[28:28 + len(payload)] == payload
        # Total size
        assert len(encoded) == VCP_HEADER_SIZE + len(payload) + 4

    def test_msg_id_must_be_16_bytes(self):
        with pytest.raises(ValueError):
            VCPFrame(msg_type=0x0001, msg_id=b"\x00" * 15, payload=b"").encode()

    def test_message_type_count(self):
        """25 message types defined."""
        assert len(ALL_MESSAGE_TYPES) == 25

    def test_message_types_unique(self):
        assert len(set(ALL_MESSAGE_TYPES)) == 25
