package gg.stier.solarclient.client.mixin;

import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.SpriteIconButton;
import net.minecraft.client.gui.screens.TitleScreen;
import org.spongepowered.asm.mixin.Final;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Draws the icons of the main-menu icon buttons 10% smaller, around their centre. */
@Mixin(SpriteIconButton.class)
public abstract class SpriteIconButtonMixin {
	private static final float SCALE = 0.9F;

	@Shadow
	@Final
	protected int spriteWidth;
	@Shadow
	@Final
	protected int spriteHeight;

	private static boolean solarclient$onTitle() {
		Minecraft mc = Minecraft.getInstance();
		return mc != null && mc.gui != null && mc.gui.screen() instanceof TitleScreen && gg.stier.solarclient.client.SolarConfig.get().menu;
	}

	@Inject(method = "extractSprite", at = @At("HEAD"))
	private void solarclient$shrink(GuiGraphicsExtractor graphics, int x, int y, CallbackInfo ci) {
		if (!solarclient$onTitle()) return;
		float cx = x + this.spriteWidth / 2.0F;
		float cy = y + this.spriteHeight / 2.0F;
		graphics.pose().pushMatrix();
		graphics.pose().translate(cx, cy);
		graphics.pose().scale(SCALE, SCALE);
		graphics.pose().translate(-cx, -cy);
	}

	@Inject(method = "extractSprite", at = @At("RETURN"))
	private void solarclient$restore(GuiGraphicsExtractor graphics, int x, int y, CallbackInfo ci) {
		if (solarclient$onTitle()) graphics.pose().popMatrix();
	}
}
