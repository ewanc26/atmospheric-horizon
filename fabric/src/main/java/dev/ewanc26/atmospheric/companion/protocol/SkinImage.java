package dev.ewanc26.atmospheric.companion.protocol;

/**
 * Pure-Java validation and status text for a v1 {@code skin.image} event.
 *
 * No Minecraft classes are used here so the rules can be exercised by the
 * plain-Java protocol self-test. The client applies the validated bytes through
 * public rendering APIs only.
 */
public final class SkinImage {
	public static final int WIDTH = 64;
	public static final int HEIGHT = 64;

	private static final byte[] PNG_MAGIC = {
			(byte) 0x89, 'P', 'N', 'G', '\r', '\n', 0x1A, '\n'
	};
	private static final byte[] IHDR = {'I', 'H', 'D', 'R'};

	private SkinImage() {
	}

	/** Validated PNG bytes and the model the publishing player selected. */
	public record Validated(byte[] png, String model) {
		public Validated {
			if (png == null) {
				throw new IllegalArgumentException("PNG bytes are required");
			}
			png = png.clone();
		}

		@Override
		public byte[] png() {
			return png.clone();
		}
	}

	/** Result shown on the HUD and on the F9 session screen. */
	public record Result(boolean applied, String message) {
		public static Result applied(String requestedModel, String currentModel) {
			String caveat = requestedModel.equals(currentModel)
					? ""
					: "; body model stays " + currentModel + " until the player info is replaced";
			return new Result(true, "Skin image applied locally" + caveat);
		}

		public static Result failed(String reason) {
			return new Result(false, "Live skin apply failed: " + reason);
		}
	}

	public static Validated validate(byte[] png, String model) throws ProtocolException {
		if (!"classic".equals(model) && !"slim".equals(model)) {
			throw new ProtocolException("skin model must be classic or slim");
		}
		if (png == null || png.length < 24) {
			throw new ProtocolException("skin image is not a PNG");
		}
		for (int index = 0; index < PNG_MAGIC.length; index++) {
			if (png[index] != PNG_MAGIC[index]) {
				throw new ProtocolException("skin image is not a PNG");
			}
		}
		for (int index = 0; index < IHDR.length; index++) {
			if (png[12 + index] != IHDR[index]) {
				throw new ProtocolException("skin PNG has no IHDR header");
			}
		}

		int width = uint32(png, 16);
		int height = uint32(png, 20);
		if (width != WIDTH || height != HEIGHT) {
			throw new ProtocolException("skin must be a 64x64 PNG (got " + width + "x" + height + ")");
		}
		return new Validated(png, model);
	}

	private static int uint32(byte[] bytes, int offset) throws ProtocolException {
		long value = ((long) (bytes[offset] & 0xFF) << 24)
				| ((long) (bytes[offset + 1] & 0xFF) << 16)
				| ((long) (bytes[offset + 2] & 0xFF) << 8)
				| (bytes[offset + 3] & 0xFFL);
		if (value > Integer.MAX_VALUE) {
			throw new ProtocolException("skin PNG dimensions are out of range");
		}
		return (int) value;
	}
}
