package gg.stier.solarclient.client.mixin;

import gg.stier.solarclient.client.GlassButton;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.screens.TitleScreen;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Main-menu buttons (and only those) are drawn as liquid glass. */
@Mixin(Button.Plain.class)
public abstract class ButtonPlainMixin {
	@Inject(method = "extractContents", at = @At("HEAD"), cancellable = true)
	private void solarclient$glass(GuiGraphicsExtractor graphics, int mouseX, int mouseY, float a, CallbackInfo ci) {
		Minecraft mc = Minecraft.getInstance();
		if (mc == null || mc.gui == null || !((mc.gui.screen() instanceof TitleScreen && gg.stier.solarclient.client.SolarConfig.get().menu) || mc.gui.screen() instanceof gg.stier.solarclient.client.SolarStyled)) return;
		AbstractWidget w = (AbstractWidget) (Object) this;
		GlassButton.draw(graphics, w.getX(), w.getY(), w.getWidth(), w.getHeight(), w.getMessage(), w.isHoveredOrFocused(), w.isActive());
		ci.cancel();
	}
}
