package dev.ewanc26.atmospheric.companion.protocol;

import java.util.BitSet;
import java.util.HashMap;
import java.util.Iterator;
import java.util.Map;

/** Reassembles chunked JSON messages. Pure Java; no Minecraft classes. */
public final class MessageReassembler {
	/** Incomplete assemblies older than this are discarded. */
	public static final long TIMEOUT_MS = 60_000L;

	private final Map<Integer, Assembly> active = new HashMap<>();

	public synchronized byte[] offer(Envelope envelope, long nowMs) throws ProtocolException {
		purgeExpired(nowMs);
		EnvelopeCodec.validateFields(envelope.kind(), envelope.totalChunks(), envelope.chunkIndex(), envelope.payload().length);

		int key = (int) envelope.messageId();
		Assembly assembly = active.get(key);

		if (assembly == null) {
			assembly = new Assembly(envelope.kind(), envelope.totalChunks(), nowMs);
			active.put(key, assembly);
		} else if (assembly.kind != envelope.kind() || assembly.total != envelope.totalChunks()) {
			active.remove(key);
			throw new ProtocolException("Reassembly state conflict for message " + Long.toUnsignedString(envelope.messageId()));
		}

		if (assembly.seen.get(envelope.chunkIndex())) {
			active.remove(key);
			throw new ProtocolException("Duplicate chunk index " + envelope.chunkIndex());
		}

		byte[] chunk = envelope.payload();
		if (assembly.bytes + chunk.length > EnvelopeCodec.MAX_MESSAGE_BYTES) {
			active.remove(key);
			throw new ProtocolException("Reassembled message exceeds 8 MiB");
		}

		assembly.chunks[envelope.chunkIndex()] = chunk;
		assembly.seen.set(envelope.chunkIndex());
		assembly.bytes += chunk.length;

		if (assembly.seen.cardinality() != assembly.total) {
			return null;
		}

		active.remove(key);
		byte[] result = new byte[assembly.bytes];
		int offset = 0;
		for (byte[] part : assembly.chunks) {
			System.arraycopy(part, 0, result, offset, part.length);
			offset += part.length;
		}
		return result;
	}

	public synchronized void purgeExpired(long nowMs) {
		Iterator<Map.Entry<Integer, Assembly>> iterator = active.entrySet().iterator();
		while (iterator.hasNext()) {
			if (nowMs - iterator.next().getValue().createdAtMs >= TIMEOUT_MS) {
				iterator.remove();
			}
		}
	}

	public synchronized void clear() {
		active.clear();
	}

	public synchronized int activeCount() {
		return active.size();
	}

	private static final class Assembly {
		private final int kind;
		private final int total;
		private final long createdAtMs;
		private final byte[][] chunks;
		private final BitSet seen;
		private int bytes;

		private Assembly(int kind, int total, long createdAtMs) {
			this.kind = kind;
			this.total = total;
			this.createdAtMs = createdAtMs;
			this.chunks = new byte[total][];
			this.seen = new BitSet(total);
			this.bytes = 0;
		}
	}
}
