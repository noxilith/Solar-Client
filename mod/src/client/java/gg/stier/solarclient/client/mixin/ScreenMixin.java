package gg.stier.solarclient.client.mixin;

import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.TitleScreen;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Blurs the title-screen panorama (the strength is set in OptionsMixin). */
@Mixin(Screen.class)
public abstract class ScreenMixin {
	@Inject(method = "extractPanorama", at = @At("TAIL"))
	private void solarclient$blur(GuiGraphicsExtractor graphics, float a, CallbackInfo ci) {
		if ((Object) this instanceof TitleScreen && gg.stier.solarclient.client.SolarConfig.get().menu) graphics.blurBeforeThisStratum();
	}

	@Inject(method = "extractRenderState", at = @At("HEAD"))
	private void solarclient$layoutIconRow(GuiGraphicsExtractor graphics, int mouseX, int mouseY, float a, CallbackInfo ci) {
		gg.stier.solarclient.client.IconRow.layout((Screen) (Object) this, ((Screen) (Object) this).children());
	}
}
