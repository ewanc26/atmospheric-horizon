package dev.ewanc26.atmospheric.companion.protocol;

/** Signals a malformed envelope, an invalid reassembly state or an invalid JSON message. */
public final class ProtocolException extends Exception {
	public ProtocolException(String message) {
		super(message);
	}

	public ProtocolException(String message, Throwable cause) {
		super(message, cause);
	}
}
