package dev.ewanc26.atmospheric.companion.client;

import java.util.Base64;
import java.util.List;

import dev.ewanc26.atmospheric.companion.protocol.EnvelopeCodec;
import dev.ewanc26.atmospheric.companion.protocol.ProtocolException;
import dev.ewanc26.atmospheric.companion.protocol.ProtocolJson;
import dev.ewanc26.atmospheric.companion.protocol.ServerEvent;
import net.fabricmc.fabric.api.client.networking.v1.ClientPlayNetworking;

/** Handles server JSON events. Never logs or displays URLs. */
final class ServerEventHandler {
	private ServerEventHandler() {
	}

	static void handle(CompanionPayload payload, ClientPlayNetworking.Context context) {
		try {
			byte[] json = CompanionNetwork.offer(payload.data(), System.currentTimeMillis());
			if (json == null) {
				return;
			}
			ServerEvent event = ProtocolJson.parseServerEvent(EnvelopeCodec.utf8(json));
			dispatch(event);
		} catch (ProtocolException | IllegalArgumentException e) {
			// Deliberately do not log the exception message: malformed payloads may contain URLs.
			CompanionState.status("Invalid companion message from server");
		}
	}

	private static void dispatch(ServerEvent event) throws ProtocolException {
		switch (event.type()) {
			case "status" -> CompanionState.status(redactUrls(event.string("text")));
			case "session.authorize" -> {
				// SECURITY: keep the capability URL in memory only. The config screen may
				// open it in the system browser or copy it for the requesting player.
				// It must never be logged, broadcast or shown in chat / on the HUD.
				CompanionState.setPendingAuthorizeUrl(event.string("url"));
				CompanionState.status("Authorization required - press F9 to open or copy the link");
			}
			case "session.ready" -> {
				CompanionState.clearPendingAuthorizeUrl();
				CompanionState.setHandle(event.string("handle"));
				CompanionState.status("Session ready as " + CompanionState.handle());
			}
			case "session.failed" -> {
				CompanionState.clearPendingAuthorizeUrl();
				CompanionState.status("Session failed: " + redactUrls(event.string("message")));
			}
			case "posted" -> CompanionState.status("Published post");
			case "playerdata.restore" -> {
				long version = event.signedLong("version");
				List<ServerEvent.Aspect> aspects = event.aspects();
				CompanionState.status("Player data v" + version + ", " + aspects.size()
						+ " aspects (server-side restore remains authoritative)");
			}
			case "skin.image" -> handleSkinImage(event);
			default -> throw new ProtocolException("Unhandled server event type");
		}
	}

	private static void handleSkinImage(ServerEvent event) throws ProtocolException {
		String model = event.string("model");
		if (!"classic".equals(model) && !"slim".equals(model)) {
			throw new ProtocolException("Invalid skin model");
		}
		byte[] png = Base64.getDecoder().decode(event.string("png_base64"));
		if (png.length < 8 || png[0] != (byte) 0x89 || png[1] != 'P' || png[2] != 'N' || png[3] != 'G') {
			throw new ProtocolException("Skin image is not a PNG");
		}
		// Skin replacement hooks in 26.3 are not stable enough to ship safely. Decode and
		// validate locally, then no-op with a clear status line rather than risk a crash.
		CompanionState.status("Skin image received (" + png.length + " bytes); live apply is a safe no-op");
	}

	private static String redactUrls(String text) {
		return text.replaceAll("(?i)https?://\\S+", "[link withheld]");
	}
}
