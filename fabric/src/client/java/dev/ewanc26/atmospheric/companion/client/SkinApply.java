package dev.ewanc26.atmospheric.companion.client;

import java.io.IOException;

import com.mojang.blaze3d.platform.NativeImage;

import dev.ewanc26.atmospheric.companion.protocol.ProtocolException;
import dev.ewanc26.atmospheric.companion.protocol.SkinImage;
import net.minecraft.client.Minecraft;
import net.minecraft.client.multiplayer.ClientPacketListener;
import net.minecraft.client.multiplayer.PlayerInfo;
import net.minecraft.client.renderer.texture.DynamicTexture;
import net.minecraft.core.ClientAsset;
import net.minecraft.resources.Identifier;
import net.minecraft.world.entity.player.PlayerModelType;
import net.minecraft.world.entity.player.PlayerSkin;

/**
 * Applies a validated {@code skin.image} PNG to the local player's body texture.
 *
 * Only public vanilla APIs are used: the current skin's texture path is read
 * from {@link PlayerSkin} and a new texture is registered at that path. The
 * skin profile itself (model, cape, elytra and the authoritative publish) stays
 * backend-owned; this changes only this client's rendering of the body image.
 */
public final class SkinApply {
	private SkinApply() {
	}

	public static void apply(byte[] png, String model) {
		SkinImage.Validated validated;
		try {
			validated = SkinImage.validate(png, model);
		} catch (ProtocolException e) {
			report(SkinImage.Result.failed(e.getMessage()));
			return;
		}

		Minecraft client = Minecraft.getInstance();
		if (client.player == null || client.getConnection() == null) {
			report(SkinImage.Result.failed("not in a world"));
			return;
		}
		client.execute(() -> applyOnClientThread(client, validated));
	}

	private static void applyOnClientThread(Minecraft client, SkinImage.Validated validated) {
		PlayerSkin skin = client.player.getSkin();
		if (!(skin.body() instanceof ClientAsset.DownloadedTexture)) {
			report(SkinImage.Result.failed("the current body texture is a shared default asset"));
			return;
		}

		Identifier id = skin.body().texturePath();
		if (sharedWithOtherPlayer(client, id)) {
			report(SkinImage.Result.failed("the body texture is shared with another player"));
			return;
		}

		NativeImage image;
		try {
			image = NativeImage.read(validated.png());
		} catch (IOException e) {
			report(SkinImage.Result.failed("the PNG could not be decoded"));
			return;
		}
		if (image.getWidth() != SkinImage.WIDTH || image.getHeight() != SkinImage.HEIGHT) {
			image.close();
			report(SkinImage.Result.failed("the PNG is not a 64x64 skin"));
			return;
		}

		try {
			DynamicTexture texture = new DynamicTexture(
					() -> "atmospheric-skin-" + id.getPath(), image);
			client.getTextureManager().register(id, texture);
		} catch (RuntimeException e) {
			image.close();
			report(SkinImage.Result.failed("texture registration failed"));
			return;
		}

		String currentModel = skin.model() == PlayerModelType.SLIM ? "slim" : "classic";
		report(SkinImage.Result.applied(validated.model(), currentModel));
	}

	private static boolean sharedWithOtherPlayer(Minecraft client, Identifier id) {
		ClientPacketListener connection = client.getConnection();
		for (PlayerInfo info : connection.getListedOnlinePlayers()) {
			if (info.getProfile().id().equals(client.player.getUUID())) {
				continue;
			}
			PlayerSkin other = info.getSkin();
			if (other != null && id.equals(other.body().texturePath())) {
				return true;
			}
		}
		return false;
	}

	private static void report(SkinImage.Result result) {
		CompanionState.setSkinStatus(result.message());
		CompanionState.status(result.message());
	}
}
