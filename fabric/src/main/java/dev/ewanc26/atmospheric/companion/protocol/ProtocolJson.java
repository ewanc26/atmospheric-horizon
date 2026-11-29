package dev.ewanc26.atmospheric.companion.protocol;

import java.math.BigDecimal;
import java.math.BigInteger;
import java.util.Set;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.google.gson.JsonElement;
import com.google.gson.JsonNull;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import com.google.gson.JsonPrimitive;

/** Strict, compact JSON message builders and parsers for the companion protocol. */
public final class ProtocolJson {
	public static final int VERSION = 1;
	private static final BigDecimal UINT64_MAX = new BigDecimal(new BigInteger("18446744073709551615"));
	private static final Gson GSON = new GsonBuilder().disableHtmlEscaping().serializeNulls().create();
	private static final Set<String> SERVER_TYPES = Set.of(
			"status", "session.authorize", "session.ready", "session.failed", "posted",
			"playerdata.restore", "skin.image");

	private ProtocolJson() {
	}

	public static String sessionStart(long id, String handle) {
		JsonObject object = base("session.start", id);
		object.addProperty("handle", handle);
		return gson(object);
	}

	public static String sessionStatus(long id) {
		return gson(base("session.status", id));
	}

	public static String sessionLogout(long id) {
		return gson(base("session.logout", id));
	}

	public static String postText(long id, String text) {
		JsonObject object = base("post.text", id);
		object.addProperty("text", text);
		return gson(object);
	}

	public static String postScreenshot(long id, String pngBase64, String altText, String text, boolean automatic) {
		JsonObject object = base("post.screenshot", id);
		object.addProperty("png_base64", pngBase64);
		object.addProperty("alt_text", altText);
		object.add("text", text == null ? JsonNull.INSTANCE : new JsonPrimitive(text));
		object.addProperty("automatic", automatic);
		return gson(object);
	}

	public static String snapshotPost(long id) {
		return gson(base("snapshot.post", id));
	}

	public static String playerdataFetch(long id) {
		return gson(base("playerdata.fetch", id));
	}

	public static String skinApply(long id, String pngBase64, String model) {
		if (!"classic".equals(model) && !"slim".equals(model)) {
			throw new IllegalArgumentException("Skin model must be classic or slim");
		}
		JsonObject object = base("skin.apply", id);
		object.addProperty("png_base64", pngBase64);
		object.addProperty("model", model);
		return gson(object);
	}

	public static ServerEvent parseServerEvent(String json) throws ProtocolException {
		JsonObject object;
		try {
			JsonElement parsed = JsonParser.parseString(json);
			if (!parsed.isJsonObject()) {
				throw new ProtocolException("Server message is not a JSON object");
			}
			object = parsed.getAsJsonObject();
		} catch (RuntimeException e) {
			throw new ProtocolException("Invalid server JSON", e);
		}

		JsonElement version = object.get("v");
		if (version == null || !version.isJsonPrimitive() || !version.getAsJsonPrimitive().isNumber()
				|| version.getAsInt() != VERSION) {
			throw new ProtocolException("Unsupported server message version");
		}

		JsonElement typeElement = object.get("type");
		if (typeElement == null || !typeElement.isJsonPrimitive() || !typeElement.getAsJsonPrimitive().isString()) {
			throw new ProtocolException("Server message has no type");
		}
		String type = typeElement.getAsString();
		if (!SERVER_TYPES.contains(type)) {
			throw new ProtocolException("Unknown server message type");
		}

		return new ServerEvent(type, parseId(object.get("id")), object);
	}

	private static JsonObject base(String type, long id) {
		JsonObject object = new JsonObject();
		object.addProperty("v", VERSION);
		object.addProperty("type", type);
		object.add("id", unsignedId(id));
		return object;
	}

	/** Emits a Java long as an unsigned decimal u64 so ids above Long.MAX_VALUE stay exact. */
	private static JsonPrimitive unsignedId(long id) {
		return new JsonPrimitive(new BigDecimal(Long.toUnsignedString(id)));
	}

	private static long parseId(JsonElement element) throws ProtocolException {
		if (element == null || !element.isJsonPrimitive() || !element.getAsJsonPrimitive().isNumber()) {
			throw new ProtocolException("Message has no numeric id");
		}
		try {
			BigDecimal value = element.getAsBigDecimal().stripTrailingZeros();
			if (value.scale() > 0 || value.signum() < 0 || value.compareTo(UINT64_MAX) > 0) {
				throw new ProtocolException("Message id is out of u64 range");
			}
			return value.longValue();
		} catch (NumberFormatException e) {
			throw new ProtocolException("Invalid message id", e);
		}
	}

	private static String gson(JsonObject object) {
		return GSON.toJson(object);
	}
}
