package dev.ewanc26.atmospheric.companion.protocol;

/** One decoded chunk of a protocol envelope. */
public record Envelope(int kind, long messageId, int totalChunks, int chunkIndex, byte[] payload) {
	@Override
	public byte[] payload() {
		return payload.clone();
	}
}
