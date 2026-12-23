package gg.stier.solarclient.client.mixin;

import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.LogoRenderer;
import net.minecraft.client.renderer.RenderPipelines;
import net.minecraft.resources.Identifier;
import net.minecraft.util.ARGB;
import org.spongepowered.asm.mixin.Final;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Draws the Solar Client logo in place of the Minecraft logo and the edition banner. */
@Mixin(LogoRenderer.class)
public abstract class LogoRendererMixin {
	private static final Identifier SOLAR_LOGO = Identifier.fromNamespaceAndPath("solarclient", "textures/gui/title/logo.png");
	private static final int TEX_W = 1003;
	private static final int TEX_H = 145;
	private static final int DRAW_W = 280;
	private static final int DRAW_H = 40;

	@Shadow
	@Final
	private boolean keepLogoThroughFade;

	@Inject(method = "extractRenderState(Lnet/minecraft/client/gui/GuiGraphicsExtractor;IFI)V", at = @At("HEAD"), cancellable = true)
	private void solarclient$logo(GuiGraphicsExtractor graphics, int width, float alpha, int heightOffset, CallbackInfo ci) {
		if (!gg.stier.solarclient.client.SolarConfig.get().menu) return;
		float a = this.keepLogoThroughFade ? 1.0F : alpha;
		graphics.blit(RenderPipelines.GUI_TEXTURED, SOLAR_LOGO, width / 2 - DRAW_W / 2, heightOffset + 2 + DRAW_H / 2, 0.0F, 0.0F, DRAW_W, DRAW_H, TEX_W, TEX_H, TEX_W, TEX_H, ARGB.white(a));
		ci.cancel();
	}
}
