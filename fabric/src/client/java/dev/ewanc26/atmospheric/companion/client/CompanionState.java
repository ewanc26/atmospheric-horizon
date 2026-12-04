package dev.ewanc26.atmospheric.companion.client;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.List;
import java.util.concurrent.atomic.AtomicLong;

/** Local-only client state. No credentials, bridge URL or bridge token is stored here. */
public final class CompanionState {
	private static final long HUD_TTL_MS = 8_000L;
	private static final AtomicLong NEXT_ID = new AtomicLong(System.currentTimeMillis() & 0xFFFF_FFFFL);
	private static final Deque<Line> LINES = new ArrayDeque<>();

	private static byte[] latestScreenshot;
	private static String handle = "";
	private static String pendingAuthorizeUrl;
	private static String skinStatus = "No skin image received this session";

	private CompanionState() {
	}

	public record Line(String text, long expiresAtMs) {
	}

	public static long nextId() {
		return NEXT_ID.incrementAndGet();
	}

	public static void status(String text) {
		if (text == null || text.isBlank()) {
			return;
		}
		long now = System.currentTimeMillis();
		synchronized (LINES) {
			LINES.removeIf(line -> line.expiresAtMs <= now);
			LINES.addLast(new Line(text, now + HUD_TTL_MS));
			while (LINES.size() > 3) {
				LINES.removeFirst();
			}
		}
	}

	public static List<String> visibleLines(long nowMs) {
		synchronized (LINES) {
			LINES.removeIf(line -> line.expiresAtMs <= nowMs);
			List<String> result = new ArrayList<>(LINES.size());
			for (Line line : LINES) {
				result.add(line.text());
			}
			return result;
		}
	}

	public static synchronized void setLatestScreenshot(byte[] png) {
		latestScreenshot = png == null ? null : png.clone();
	}

	public static synchronized byte[] latestScreenshot() {
		return latestScreenshot == null ? null : latestScreenshot.clone();
	}

	public static synchronized void setHandle(String value) {
		handle = value == null ? "" : value;
	}

	public static synchronized String handle() {
		return handle;
	}

	/**
	 * SECURITY: the authorization URL lives only in this field and is used exclusively by
	 * the config screen's "open in browser" / "copy to clipboard" buttons. It is never
	 * logged, broadcast, displayed in chat or rendered on the HUD.
	 */
	public static synchronized void setPendingAuthorizeUrl(String url) {
		pendingAuthorizeUrl = url;
	}

	public static synchronized String pendingAuthorizeUrl() {
		return pendingAuthorizeUrl;
	}

	public static synchronized void clearPendingAuthorizeUrl() {
		pendingAuthorizeUrl = null;
	}

	public static synchronized void setSkinStatus(String value) {
		skinStatus = value == null || value.isBlank()
				? "No skin image received this session"
				: value;
	}

	public static synchronized String skinStatus() {
		return skinStatus;
	}

	public static void clearSession() {
		setHandle("");
		clearPendingAuthorizeUrl();
		setSkinStatus(null);
		synchronized (LINES) {
			LINES.clear();
		}
	}
}
