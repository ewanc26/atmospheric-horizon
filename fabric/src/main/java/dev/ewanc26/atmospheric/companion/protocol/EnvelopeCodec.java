package dev.ewanc26.atmospheric.companion.protocol;

import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/**
 * Pure-Java codec for the binary envelope shared with the Pumpkin bridge.
 *
 * <pre>
 * 0..4   ASCII "ATMP"
 * 4      version = 1
 * 5      kind (0 = client JSON command, 1 = server JSON event)
 * 6..10  little-endian u32 message id
 * 10..12 little-endian u16 total chunks
 * 12..14 little-endian u16 chunk index
 * 14..16 little-endian u16 payload length
 * 16..   UTF-8 JSON bytes
 * </pre>
 */
public final class EnvelopeCodec {
	public static final byte MAGIC_0 = 'A';
	public static final byte MAGIC_1 = 'T';
	public static final byte MAGIC_2 = 'M';
	public static final byte MAGIC_3 = 'P';
	public static final int VERSION = 1;
	public static final int KIND_CLIENT = 0;
	public static final int KIND_SERVER = 1;
	public static final int HEADER_LENGTH = 16;
	public static final int MAX_CHUNK_PAYLOAD = 28672;
	public static final int MAX_CHUNKS = 4096;
	public static final int MAX_MESSAGE_BYTES = 8 * 1024 * 1024;
	/** Vanilla custom payload limit; header + chunk must fit inside it. */
	public static final int MAX_WIRE_BYTES = 32767;

	private EnvelopeCodec() {
	}

	static {
		if (HEADER_LENGTH + MAX_CHUNK_PAYLOAD > MAX_WIRE_BYTES) {
			throw new IllegalStateException("Protocol chunk limit exceeds the vanilla custom payload limit");
		}
	}

	public static byte[] encode(int kind, long messageId, int totalChunks, int chunkIndex, byte[] payload) throws ProtocolException {
		validateFields(kind, totalChunks, chunkIndex, payload.length);

		byte[] wire = new byte[HEADER_LENGTH + payload.length];
		wire[0] = MAGIC_0;
		wire[1] = MAGIC_1;
		wire[2] = MAGIC_2;
		wire[3] = MAGIC_3;
		wire[4] = (byte) VERSION;
		wire[5] = (byte) kind;
		putU32LE(wire, 6, messageId);
		putU16LE(wire, 10, totalChunks);
		putU16LE(wire, 12, chunkIndex);
		putU16LE(wire, 14, payload.length);
		System.arraycopy(payload, 0, wire, HEADER_LENGTH, payload.length);
		return wire;
	}

	public static Envelope decode(byte[] wire) throws ProtocolException {
		if (wire == null || wire.length < HEADER_LENGTH) {
			throw new ProtocolException("Envelope is shorter than its 16-byte header");
		}
		if (wire[0] != MAGIC_0 || wire[1] != MAGIC_1 || wire[2] != MAGIC_2 || wire[3] != MAGIC_3) {
			throw new ProtocolException("Bad envelope magic");
		}
		if ((wire[4] & 0xFF) != VERSION) {
			throw new ProtocolException("Unsupported envelope version");
		}

		int kind = wire[5] & 0xFF;
		long messageId = getU32LE(wire, 6);
		int totalChunks = getU16LE(wire, 10);
		int chunkIndex = getU16LE(wire, 12);
		int length = getU16LE(wire, 14);

		if (length != wire.length - HEADER_LENGTH) {
			throw new ProtocolException("Envelope length field does not match the payload");
		}
		validateFields(kind, totalChunks, chunkIndex, length);
		return new Envelope(kind, messageId, totalChunks, chunkIndex, Arrays.copyOfRange(wire, HEADER_LENGTH, wire.length));
	}

	public static void validateFields(int kind, int totalChunks, int chunkIndex, int length) throws ProtocolException {
		if (kind != KIND_CLIENT && kind != KIND_SERVER) {
			throw new ProtocolException("Unknown envelope kind: " + kind);
		}
		if (totalChunks <= 0 || totalChunks > MAX_CHUNKS) {
			throw new ProtocolException("Invalid chunk count: " + totalChunks);
		}
		if (chunkIndex < 0 || chunkIndex >= totalChunks) {
			throw new ProtocolException("Invalid chunk index: " + chunkIndex + " of " + totalChunks);
		}
		if (length < 0 || length > MAX_CHUNK_PAYLOAD) {
			throw new ProtocolException("Invalid chunk payload length: " + length);
		}
	}

	/** Splits JSON bytes into envelopes data chunks. Returns an empty list for empty input. */
	public static List<byte[]> chunks(byte[] payload) {
		List<byte[]> result = new ArrayList<>();
		for (int offset = 0; offset < payload.length; offset += MAX_CHUNK_PAYLOAD) {
			int length = Math.min(MAX_CHUNK_PAYLOAD, payload.length - offset);
			result.add(Arrays.copyOfRange(payload, offset, offset + length));
		}
		return result;
	}

	public static byte[] utf8(String value) {
		return value.getBytes(StandardCharsets.UTF_8);
	}

	public static String utf8(byte[] value) {
		return new String(value, StandardCharsets.UTF_8);
	}

	private static void putU16LE(byte[] target, int offset, int value) {
		target[offset] = (byte) value;
		target[offset + 1] = (byte) (value >>> 8);
	}

	private static void putU32LE(byte[] target, int offset, long value) {
		target[offset] = (byte) value;
		target[offset + 1] = (byte) (value >>> 8);
		target[offset + 2] = (byte) (value >>> 16);
		target[offset + 3] = (byte) (value >>> 24);
	}

	private static int getU16LE(byte[] source, int offset) {
		return (source[offset] & 0xFF) | ((source[offset + 1] & 0xFF) << 8);
	}

	private static long getU32LE(byte[] source, int offset) {
		return (source[offset] & 0xFFL)
				| ((source[offset + 1] & 0xFFL) << 8)
				| ((source[offset + 2] & 0xFFL) << 16)
				| ((source[offset + 3] & 0xFFL) << 24);
	}
}
