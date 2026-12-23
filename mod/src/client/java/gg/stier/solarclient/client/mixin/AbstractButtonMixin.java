package gg.stier.solarclient.client.mixin;

import gg.stier.solarclient.client.GlassButton;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.AbstractButton;
import net.minecraft.client.gui.screens.TitleScreen;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** The small icon buttons on the main menu (friends, language, accessibility) get the glass background too. */
@Mixin(AbstractButton.class)
public abstract class AbstractButtonMixin {
	@Inject(method = "extractDefaultSprite", at = @At("HEAD"), cancellable = true)
	private void solarclient$glass(GuiGraphicsExtractor graphics, CallbackInfo ci) {
		Minecraft mc = Minecraft.getInstance();
		if (mc == null || mc.gui == null || !((mc.gui.screen() instanceof TitleScreen && gg.stier.solarclient.client.SolarConfig.get().menu) || mc.gui.screen() instanceof gg.stier.solarclient.client.SolarStyled)) return;
		AbstractButton b = (AbstractButton) (Object) this;
		GlassButton.background(graphics, b.getX(), b.getY(), b.getWidth(), b.getHeight(), b.isHoveredOrFocused(), b.isActive());
		ci.cancel();
	}
}
