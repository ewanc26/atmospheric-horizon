package dev.ewanc26.atmospheric.companion.client;

import java.io.File;
import java.io.IOException;
import java.nio.file.Files;
import java.util.Arrays;
import java.util.Base64;

import dev.ewanc26.atmospheric.companion.protocol.ProtocolJson;
import net.minecraft.client.Minecraft;
import net.minecraft.client.Screenshot;

/** Captures PNGs locally; filesystem paths never leave the client. */
public final class ScreenshotCapture {
	private ScreenshotCapture() {
	}

	/** Posts the in-memory latest screenshot, or captures one if none is cached yet. */
	public static void postLatest() {
		byte[] latest = CompanionState.latestScreenshot();
		if (latest == null) {
			captureAndPost();
		} else {
			post(latest);
		}
	}

	/** Uses the vanilla framebuffer capture path and reads the resulting PNG locally. */
	public static void captureAndPost() {
		Minecraft client = Minecraft.getInstance();
		if (client == null || client.level == null || client.player == null) {
			return;
		}

		try {
			Screenshot.grab(client.gameDirectory, client.gameRenderer.mainRenderTarget(), message -> {
				byte[] png = null;
				try {
					png = newestScreenshot(client.gameDirectory);
				} catch (IOException ignored) {
					// Status is set below without exposing a filesystem path.
				}
				byte[] captured = png;
				client.execute(() -> {
					if (captured == null) {
						CompanionState.status("Screenshot capture failed");
					} else {
						CompanionState.setLatestScreenshot(captured);
						post(captured);
					}
				});
			});
			CompanionState.status("Capturing screenshot...");
		} catch (RuntimeException e) {
			// Fallback: read the newest vanilla screenshot from disk. Only PNG bytes are sent.
			try {
				byte[] png = newestScreenshot(client.gameDirectory);
				CompanionState.setLatestScreenshot(png);
				post(png);
			} catch (IOException ignored) {
				CompanionState.status("Screenshot capture failed");
			}
		}
	}

	private static void post(byte[] png) {
		long id = CompanionState.nextId();
		String json = ProtocolJson.postScreenshot(
				id,
				Base64.getEncoder().encodeToString(png),
				"Screenshot captured by Atmospheric Horizon Companion",
				null,
				false);
		CompanionNetwork.sendJson(json);
		CompanionState.status("Screenshot queued for posting");
	}

	/** Reads the newest PNG in the vanilla screenshots directory. Path is never transmitted. */
	private static byte[] newestScreenshot(File gameDirectory) throws IOException {
		File directory = new File(gameDirectory, Screenshot.SCREENSHOT_DIR);
		File[] files = directory.listFiles((dir, name) -> name.toLowerCase().endsWith(".png"));
		if (files == null || files.length == 0) {
			return null;
		}
		Arrays.sort(files, (a, b) -> Long.compare(b.lastModified(), a.lastModified()));
		File newest = files[0];
		byte[] bytes = Files.readAllBytes(newest.toPath());
		if (bytes.length < 8 || bytes[0] != (byte) 0x89 || bytes[1] != 'P' || bytes[2] != 'N' || bytes[3] != 'G') {
			return null;
		}
		return bytes;
	}
}
