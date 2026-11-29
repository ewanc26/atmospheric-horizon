package dev.ewanc26.atmospheric.companion.protocol;

import java.util.ArrayList;
import java.util.List;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;

/** Parsed server event. The raw URL is never logged by the client. */
public record ServerEvent(String type, long id, JsonObject json) {
	public record Aspect(String name, String data) {
	}

	public String string(String key) throws ProtocolException {
		JsonElement element = json.get(key);
		if (element == null || !element.isJsonPrimitive() || !element.getAsJsonPrimitive().isString()) {
			throw new ProtocolException("Missing or invalid string field: " + key);
		}
		return element.getAsString();
	}

	public long signedLong(String key) throws ProtocolException {
		JsonElement element = json.get(key);
		if (element == null || !element.isJsonPrimitive() || !element.getAsJsonPrimitive().isNumber()) {
			throw new ProtocolException("Missing or invalid number field: " + key);
		}
		try {
			return element.getAsLong();
		} catch (RuntimeException e) {
			throw new ProtocolException("Number field out of i64 range: " + key, e);
		}
	}

	public List<Aspect> aspects() throws ProtocolException {
		JsonElement element = json.get("aspects");
		if (element == null || !element.isJsonArray()) {
			throw new ProtocolException("Missing aspects array");
		}
		JsonArray array = element.getAsJsonArray();
		List<Aspect> result = new ArrayList<>(array.size());
		for (JsonElement item : array) {
			if (!item.isJsonObject()) {
				throw new ProtocolException("Aspect entry is not an object");
			}
			JsonObject object = item.getAsJsonObject();
			JsonElement name = object.get("name");
			JsonElement data = object.get("data");
			if (name == null || !name.isJsonPrimitive() || !name.getAsJsonPrimitive().isString()
					|| data == null || !data.isJsonPrimitive() || !data.getAsJsonPrimitive().isString()) {
				throw new ProtocolException("Aspect requires string name and data");
			}
			result.add(new Aspect(name.getAsString(), data.getAsString()));
		}
		return result;
	}
}
