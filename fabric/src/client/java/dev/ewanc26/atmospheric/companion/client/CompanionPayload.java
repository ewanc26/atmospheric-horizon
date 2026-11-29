package dev.ewanc26.atmospheric.companion.client;

import net.minecraft.network.RegistryFriendlyByteBuf;
import net.minecraft.network.codec.StreamCodec;
import net.minecraft.network.protocol.common.custom.CustomPacketPayload;
import net.minecraft.resources.Identifier;
import net.minecraft.network.FriendlyByteBuf;

/**
 * Raw binary envelope transported in a vanilla custom payload.
 *
 * The payload type id is atmospheric:play for both directions. The inner bytes use the
 * ATMP envelope codec; a chunk is at most 28672 bytes, so header + chunk stays below
 * the 32767-byte vanilla custom payload limit.
 */
public record CompanionPayload(byte[] data) implements CustomPacketPayload {
	public static final Identifier ID = Identifier.fromNamespaceAndPath("atmospheric", "play");
	public static final Type<CompanionPayload> TYPE = new Type<>(ID);
	public static final StreamCodec<RegistryFriendlyByteBuf, CompanionPayload> CODEC =
			CustomPacketPayload.codec(CompanionPayload::write, CompanionPayload::read);

	@Override
	public Type<? extends CustomPacketPayload> type() {
		return TYPE;
	}

	private static CompanionPayload read(FriendlyByteBuf buffer) {
		return new CompanionPayload(buffer.readByteArray(32767));
	}

	private void write(FriendlyByteBuf buffer) {
		buffer.writeByteArray(data);
	}
}
