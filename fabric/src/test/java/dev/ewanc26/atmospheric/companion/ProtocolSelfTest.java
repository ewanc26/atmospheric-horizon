package dev.ewanc26.atmospheric.companion;

import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.List;

import dev.ewanc26.atmospheric.companion.protocol.Envelope;
import dev.ewanc26.atmospheric.companion.protocol.EnvelopeCodec;
import dev.ewanc26.atmospheric.companion.protocol.MessageReassembler;
import dev.ewanc26.atmospheric.companion.protocol.ProtocolException;
import dev.ewanc26.atmospheric.companion.protocol.ProtocolJson;
import dev.ewanc26.atmospheric.companion.protocol.ServerEvent;
import dev.ewanc26.atmospheric.companion.protocol.SkinImage;

/** Plain Java self-test invoked by the Gradle protocolTest task. */
public final class ProtocolSelfTest {
	private ProtocolSelfTest() {
	}

	public static void main(String[] args) throws Exception {
		envelopeRoundTrip();
		invalidEnvelopes();
		reassembly();
		timeout();
		jsonCommands();
		jsonEvents();
		skinImage();
		System.out.println("ProtocolSelfTest: all checks passed");
	}

	private static void envelopeRoundTrip() throws ProtocolException {
		byte[] payload = "hello".getBytes(StandardCharsets.UTF_8);
		byte[] wire = EnvelopeCodec.encode(EnvelopeCodec.KIND_CLIENT, 0x01020304L, 2, 1, payload);
		check(wire.length == EnvelopeCodec.HEADER_LENGTH + payload.length, "wire length");
		Envelope envelope = EnvelopeCodec.decode(wire);
		check(envelope.kind() == EnvelopeCodec.KIND_CLIENT, "kind");
		check(envelope.messageId() == 0x01020304L, "message id");
		check(envelope.totalChunks() == 2, "total chunks");
		check(envelope.chunkIndex() == 1, "chunk index");
		check(Arrays.equals(envelope.payload(), payload), "payload");
	}

	private static void invalidEnvelopes() throws ProtocolException {
		byte[] good = EnvelopeCodec.encode(EnvelopeCodec.KIND_SERVER, 1L, 1, 0, EnvelopeCodec.utf8("{}"));
		byte[] badMagic = good.clone();
		badMagic[0] = 'X';
		expectProtocol(() -> EnvelopeCodec.decode(badMagic));

		byte[] badVersion = good.clone();
		badVersion[4] = 2;
		expectProtocol(() -> EnvelopeCodec.decode(badVersion));

		byte[] badKind = good.clone();
		badKind[5] = 9;
		expectProtocol(() -> EnvelopeCodec.decode(badKind));

		byte[] badIndex = good.clone();
		badIndex[12] = 3;
		expectProtocol(() -> EnvelopeCodec.decode(badIndex));

		byte[] badLength = good.clone();
		badLength[14] = 1;
		expectProtocol(() -> EnvelopeCodec.decode(badLength));
	}

	private static void reassembly() throws ProtocolException {
		byte[] message = new byte[EnvelopeCodec.MAX_CHUNK_PAYLOAD + 10];
		Arrays.fill(message, (byte) 'x');
		List<byte[]> chunks = EnvelopeCodec.chunks(message);
		check(chunks.size() == 2, "chunk count");

		MessageReassembler assembler = new MessageReassembler();
		byte[] first = EnvelopeCodec.encode(EnvelopeCodec.KIND_SERVER, 7L, 2, 0, chunks.get(0));
		byte[] second = EnvelopeCodec.encode(EnvelopeCodec.KIND_SERVER, 7L, 2, 1, chunks.get(1));
		check(assembler.offer(EnvelopeCodec.decode(first), 0L) == null, "first chunk incomplete");
		byte[] result = assembler.offer(EnvelopeCodec.decode(second), 10L);
		check(Arrays.equals(result, message), "reassembled message");
		check(assembler.activeCount() == 0, "assembly cleared");

		expectProtocol(() -> {
			MessageReassembler duplicate = new MessageReassembler();
			duplicate.offer(EnvelopeCodec.decode(first), 0L);
			duplicate.offer(EnvelopeCodec.decode(first), 1L);
		});

		expectProtocol(() -> {
			MessageReassembler tooBig = new MessageReassembler();
			byte[] chunk = new byte[EnvelopeCodec.MAX_CHUNK_PAYLOAD];
			int count = EnvelopeCodec.MAX_MESSAGE_BYTES / EnvelopeCodec.MAX_CHUNK_PAYLOAD + 1;
			for (int i = 0; i < count; i++) {
				byte[] wire = EnvelopeCodec.encode(EnvelopeCodec.KIND_SERVER, 9L, count, i, chunk);
				tooBig.offer(EnvelopeCodec.decode(wire), 0L);
			}
		});
	}

	private static void timeout() throws ProtocolException {
		MessageReassembler assembler = new MessageReassembler();
		byte[] wire = EnvelopeCodec.encode(EnvelopeCodec.KIND_SERVER, 11L, 2, 0, EnvelopeCodec.utf8("{}"));
		assembler.offer(EnvelopeCodec.decode(wire), 0L);
		check(assembler.activeCount() == 1, "assembly active");
		assembler.purgeExpired(MessageReassembler.TIMEOUT_MS - 1);
		check(assembler.activeCount() == 1, "assembly still active before timeout");
		assembler.purgeExpired(MessageReassembler.TIMEOUT_MS);
		check(assembler.activeCount() == 0, "assembly expired");
	}

	private static void jsonCommands() {
		check("{\"v\":1,\"type\":\"session.start\",\"id\":42,\"handle\":\"alice.bsky.social\"}"
				.equals(ProtocolJson.sessionStart(42L, "alice.bsky.social")), "session.start JSON");
		check("{\"v\":1,\"type\":\"session.status\",\"id\":43}".equals(ProtocolJson.sessionStatus(43L)),
				"session.status JSON");
		check("{\"v\":1,\"type\":\"session.logout\",\"id\":44}".equals(ProtocolJson.sessionLogout(44L)),
				"session.logout JSON");
		check("{\"v\":1,\"type\":\"post.text\",\"id\":45,\"text\":\"hi \\\"there\\\"\"}"
				.equals(ProtocolJson.postText(45L, "hi \"there\"")), "post.text JSON");
		check("{\"v\":1,\"type\":\"post.screenshot\",\"id\":46,\"png_base64\":\"AA==\",\"alt_text\":\"shot\",\"text\":null,\"automatic\":false}"
				.equals(ProtocolJson.postScreenshot(46L, "AA==", "shot", null, false)), "post.screenshot JSON");
		check("{\"v\":1,\"type\":\"snapshot.post\",\"id\":47}".equals(ProtocolJson.snapshotPost(47L)),
				"snapshot.post JSON");
		check("{\"v\":1,\"type\":\"playerdata.fetch\",\"id\":48}".equals(ProtocolJson.playerdataFetch(48L)),
				"playerdata.fetch JSON");
		check("{\"v\":1,\"type\":\"skin.apply\",\"id\":49,\"png_base64\":\"AA==\",\"model\":\"slim\"}"
				.equals(ProtocolJson.skinApply(49L, "AA==", "slim")), "skin.apply JSON");
		check(ProtocolJson.sessionStart(-1L, "x").contains("\"id\":18446744073709551615"), "u64 id encoding");
	}

	private static void jsonEvents() throws ProtocolException {
		ServerEvent status = ProtocolJson.parseServerEvent("{\"v\":1,\"type\":\"status\",\"id\":1,\"text\":\"Ready\"}");
		check("status".equals(status.type()) && "Ready".equals(status.string("text")), "status event");

		ServerEvent authorize = ProtocolJson.parseServerEvent(
				"{\"v\":1,\"type\":\"session.authorize\",\"id\":2,\"url\":\"https://example.invalid/auth\"}");
		check("session.authorize".equals(authorize.type())
				&& authorize.string("url").contains("example.invalid"), "authorize event");

		ServerEvent restore = ProtocolJson.parseServerEvent(
				"{\"v\":1,\"type\":\"playerdata.restore\",\"id\":3,\"version\":7,\"aspects\":[{\"name\":\"a\",\"data\":\"AA==\"}]}");
		check(restore.signedLong("version") == 7L, "restore version");
		check(restore.aspects().size() == 1 && "a".equals(restore.aspects().get(0).name()), "restore aspects");

		ServerEvent skin = ProtocolJson.parseServerEvent(
				"{\"v\":1,\"type\":\"skin.image\",\"id\":4,\"did\":\"did:plc:x\",\"png_base64\":\"AA==\",\"model\":\"classic\"}");
		check("classic".equals(skin.string("model")), "skin event");

		expectProtocol(() -> {
			try {
				ProtocolJson.parseServerEvent("{\"v\":2,\"type\":\"status\",\"id\":1,\"text\":\"x\"}");
			} catch (ProtocolException e) {
				throw new RuntimeException(e);
			}
		});
	}

	private static void skinImage() throws ProtocolException {
		byte[] png = pngHeader(64, 64);
		SkinImage.Validated validated = SkinImage.validate(png, "slim");
		check("slim".equals(validated.model()), "skin model");
		check(Arrays.equals(png, validated.png()), "validated PNG bytes");

		expectProtocol(() -> SkinImage.validate(png, "wide"));
		expectProtocol(() -> SkinImage.validate(new byte[] {(byte) 0x89, 'P'}, "classic"));
		expectProtocol(() -> SkinImage.validate(pngHeader(32, 32), "classic"));
		expectProtocol(() -> SkinImage.validate(pngHeader(128, 64), "classic"));

		SkinImage.Result sameModel = SkinImage.Result.applied("classic", "classic");
		check(sameModel.applied() && !sameModel.message().contains("model stays"), "skin applied status");
		SkinImage.Result otherModel = SkinImage.Result.applied("slim", "classic");
		check(otherModel.applied() && otherModel.message().contains("model stays classic"),
				"skin applied model caveat");
		SkinImage.Result failed = SkinImage.Result.failed("texture is shared");
		check(!failed.applied()
				&& "Live skin apply failed: texture is shared".equals(failed.message()), "skin failure status");
	}

	private static byte[] pngHeader(int width, int height) {
		byte[] header = new byte[24];
		header[0] = (byte) 0x89;
		header[1] = 'P';
		header[2] = 'N';
		header[3] = 'G';
		header[4] = '\r';
		header[5] = '\n';
		header[6] = 0x1A;
		header[7] = '\n';
		header[11] = 13;
		header[12] = 'I';
		header[13] = 'H';
		header[14] = 'D';
		header[15] = 'R';
		header[19] = (byte) width;
		header[23] = (byte) height;
		return header;
	}

	@FunctionalInterface
	private interface ThrowingRunnable {
		void run() throws Exception;
	}

	private static void expectProtocol(ThrowingRunnable action) {
		try {
			action.run();
		} catch (ProtocolException e) {
			return;
		} catch (RuntimeException e) {
			if (e.getCause() instanceof ProtocolException) {
				return;
			}
			throw new AssertionError("Expected ProtocolException, got " + e, e);
		} catch (Exception e) {
			throw new AssertionError("Expected ProtocolException, got " + e, e);
		}
		throw new AssertionError("Expected ProtocolException");
	}

	private static void check(boolean condition, String message) {
		if (!condition) {
			throw new AssertionError("Failed: " + message);
		}
	}
}
