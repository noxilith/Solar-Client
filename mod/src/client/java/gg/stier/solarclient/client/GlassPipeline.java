package gg.stier.solarclient.client;

import com.mojang.blaze3d.vertex.DefaultVertexFormat;
import com.mojang.renderpearl.api.pipeline.BlendFunction;
import com.mojang.renderpearl.api.pipeline.ColorTargetState;
import com.mojang.renderpearl.api.pipeline.PrimitiveTopology;
import com.mojang.renderpearl.api.pipeline.RenderPipeline;
import net.minecraft.client.renderer.BindGroupLayouts;
import net.minecraft.resources.Identifier;

/** The GPU pipeline behind the glass buttons: a textured GUI quad (like vanilla's) with our own fragment shader. */
public final class GlassPipeline {
	public static final RenderPipeline GLASS = RenderPipeline.builder()
			.withBindGroupLayout(BindGroupLayouts.GLOBALS)
			.withBindGroupLayout(BindGroupLayouts.PROJECTION)
			.withBindGroupLayout(BindGroupLayouts.DYNAMIC_TRANSFORMS)
			.withBindGroupLayout(BindGroupLayouts.SAMPLER0)
			.withLocation(Identifier.fromNamespaceAndPath("solarclient", "pipeline/glass"))
			.withVertexShader(Identifier.fromNamespaceAndPath("solarclient", "core/glass"))
			.withFragmentShader(Identifier.fromNamespaceAndPath("solarclient", "core/glass"))
			.withColorTargetState(new ColorTargetState(BlendFunction.TRANSLUCENT))
			.withVertexBinding(0, DefaultVertexFormat.POSITION_TEX_COLOR)
			.withPrimitiveTopology(PrimitiveTopology.QUADS)
			.build();

	private GlassPipeline() {}
}
