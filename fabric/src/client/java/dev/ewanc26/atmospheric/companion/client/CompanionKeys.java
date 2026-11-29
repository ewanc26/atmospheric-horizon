package dev.ewanc26.atmospheric.companion.client;

import com.mojang.blaze3d.platform.InputConstants;

import dev.ewanc26.atmospheric.companion.protocol.ProtocolJson;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.client.keymapping.v1.KeyMappingHelper;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Minecraft;
import net.minecraft.resources.Identifier;

/** Fabric keybind registration and polling. Actions run only while in a world. */
public final class CompanionKeys {
	private static final KeyMapping.Category CATEGORY =
			KeyMapping.Category.register(Identifier.fromNamespaceAndPath("atmospheric-horizon-companion", "general"));

	public static final KeyMapping POST_TEXT = key("post_text", InputConstants.KEY_G);
	public static final KeyMapping POST_SCREENSHOT = key("post_screenshot", InputConstants.KEY_V);
	public static final KeyMapping SNAPSHOT = key("snapshot_post", InputConstants.KEY_B);
	public static final KeyMapping STATUS = key("session_status", InputConstants.KEY_H);
	public static final KeyMapping SCREEN = key("config_screen", InputConstants.KEY_F9);

	private CompanionKeys() {
	}

	private static KeyMapping key(String name, int code) {
		return KeyMappingHelper.registerKeyMapping(new KeyMapping(
				"key.atmospheric." + name, InputConstants.Type.KEYBOARD, code, CATEGORY));
	}

	public static void register() {
		ClientTickEvents.END_CLIENT_TICK.register(CompanionKeys::tick);
	}

	private static void tick(Minecraft client) {
		if (client == null || client.level == null || client.player == null || client.getConnection() == null) {
			return;
		}
		CompanionNetwork.purgeExpired(System.currentTimeMillis());

		if (POST_TEXT.consumeClick()) {
			var pos = client.player.blockPosition();
			String dimension = client.level.dimension().identifier().toString();
			String text = "Location: " + pos.getX() + ", " + pos.getY() + ", " + pos.getZ() + " in " + dimension;
			CompanionNetwork.sendJson(ProtocolJson.postText(CompanionState.nextId(), text));
			CompanionState.status("Location queued for posting");
		}
		if (POST_SCREENSHOT.consumeClick()) {
			ScreenshotCapture.postLatest();
		}
		if (SNAPSHOT.consumeClick()) {
			CompanionNetwork.sendJson(ProtocolJson.snapshotPost(CompanionState.nextId()));
			CompanionState.status("Snapshot publish requested");
		}
		if (STATUS.consumeClick()) {
			CompanionNetwork.sendJson(ProtocolJson.sessionStatus(CompanionState.nextId()));
			CompanionState.status("Session status requested");
		}
		if (SCREEN.consumeClick()) {
			client.setScreenAndShow(CompanionScreen.isOpen() ? null : new CompanionScreen());
		}
	}
}
