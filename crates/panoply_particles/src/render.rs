//! The particle draw path: each visible emitter's particles, simulated on the CPU, drawn as one
//! instanced draw of camera-facing quads in the transparent pass, depth-tested against the scene
//! without writing depth. All emitters' particles share one storage buffer, which the shader
//! indexes by instance; an emitter's draw is its range of it.

use std::ops::Range;

use bevy::{
    core_pipeline::core_3d::{Transparent3d, TransparentSortingInfo3d, CORE_3D_DEPTH_FORMAT},
    ecs::{
        query::ROQueryItem,
        system::{
            lifetimeless::{Read, SRes},
            SystemParamItem,
        },
    },
    platform::collections::HashMap,
    prelude::*,
    render::{
        camera::ExtractedCamera,
        render_asset::RenderAssets,
        render_phase::{
            AddRenderCommand, DrawFunctions, PhaseItem, PhaseItemExtraIndex, RenderCommand,
            RenderCommandResult, SetItemPipeline, TrackedRenderPass, ViewSortedRenderPhases,
        },
        render_resource::{
            binding_types::{sampler, storage_buffer_read_only, texture_2d, uniform_buffer},
            BindGroup, BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries,
            BlendComponent, BlendFactor, BlendOperation, BlendState, ColorTargetState, ColorWrites,
            CompareFunction, DepthStencilState, FragmentState, MultisampleState, PipelineCache,
            PrimitiveState, RenderPipelineDescriptor, SamplerBindingType, ShaderStages,
            SpecializedRenderPipeline, SpecializedRenderPipelines, StorageBuffer, TextureFormat,
            TextureSampleType, VertexState,
        },
        renderer::{RenderDevice, RenderQueue},
        sync_world::RenderEntity,
        texture::GpuImage,
        view::{
            ExtractedView, RenderVisibleEntities, ViewUniform, ViewUniformOffset, ViewUniforms,
        },
        Extract, GpuResourceAppExt, Render, RenderApp, RenderSystems,
    },
};

use crate::{
    effect::ParticleBlend,
    emitter::{ParticleEmitter, ParticleInstance, ParticleInstances},
};

pub(crate) struct ParticleRenderPlugin;

impl Plugin for ParticleRenderPlugin {
    fn build(&self, app: &mut App) {
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render_app
            .init_resource::<ParticleBuffer>()
            .init_resource::<ParticleBindGroups>()
            .init_resource::<SpecializedRenderPipelines<ParticlePipeline>>()
            .init_gpu_resource::<ParticlePipeline>()
            .add_render_command::<Transparent3d, DrawParticles>()
            .add_systems(ExtractSchedule, extract_particles)
            .add_systems(Render, queue_particles.in_set(RenderSystems::Queue))
            .add_systems(
                Render,
                prepare_particle_buffer.in_set(RenderSystems::PrepareResources),
            )
            .add_systems(
                Render,
                prepare_particle_bind_groups.in_set(RenderSystems::PrepareBindGroups),
            );
    }
}

/// An emitter's particles, copied into the render world.
#[derive(Component)]
struct ExtractedParticles {
    instances: Vec<ParticleInstance>,
    texture: AssetId<Image>,
    center: Vec3,
    blend: ParticleBlend,
}

/// An emitter's range of the instances in [`ParticleBuffer`].
#[derive(Component)]
struct ParticleBatch(Range<u32>);

/// Every visible emitter's particles, end to end.
#[derive(Resource, Default)]
struct ParticleBuffer(StorageBuffer<Vec<ParticleInstance>>);

/// A bind group of the instances and a texture, for each texture drawn this frame.
#[derive(Resource, Default)]
struct ParticleBindGroups(HashMap<AssetId<Image>, BindGroup>);

/// A view's uniforms, as the particle shader binds them.
#[derive(Component)]
struct ParticleViewBindGroup(BindGroup);

fn extract_particles(
    mut commands: Commands,
    emitters: Extract<Query<(RenderEntity, &ParticleEmitter, &ParticleInstances)>>,
) {
    let extracted: Vec<_> = emitters
        .iter()
        .map(|(entity, emitter, drawn)| {
            (
                entity,
                ExtractedParticles {
                    instances: drawn.instances.clone(),
                    texture: emitter.texture.id(),
                    center: drawn.center,
                    blend: drawn.blend,
                },
            )
        })
        .collect();
    commands.try_insert_batch(extracted);
}

fn prepare_particle_buffer(
    mut commands: Commands,
    emitters: Query<(Entity, &ExtractedParticles)>,
    mut buffer: ResMut<ParticleBuffer>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
) {
    let instances = buffer.0.get_mut();
    instances.clear();
    for (entity, extracted) in &emitters {
        let start = instances.len() as u32;
        instances.extend_from_slice(&extracted.instances);
        commands
            .entity(entity)
            .insert(ParticleBatch(start..instances.len() as u32));
    }
    if !instances.is_empty() {
        buffer.0.write_buffer(&device, &queue);
    }
}

fn prepare_particle_bind_groups(
    mut commands: Commands,
    device: Res<RenderDevice>,
    pipeline: Res<ParticlePipeline>,
    pipeline_cache: Res<PipelineCache>,
    view_uniforms: Res<ViewUniforms>,
    views: Query<Entity, With<ViewUniformOffset>>,
    emitters: Query<&ExtractedParticles>,
    buffer: Res<ParticleBuffer>,
    images: Res<RenderAssets<GpuImage>>,
    mut bind_groups: ResMut<ParticleBindGroups>,
) {
    if let Some(binding) = view_uniforms.uniforms.binding() {
        let layout = pipeline_cache.get_bind_group_layout(&pipeline.view_layout);
        for view in &views {
            let bind_group = device.create_bind_group(
                "particle_view_bind_group",
                &layout,
                &BindGroupEntries::single(binding.clone()),
            );
            commands
                .entity(view)
                .insert(ParticleViewBindGroup(bind_group));
        }
    }
    bind_groups.0.clear();
    let Some(instances) = buffer.0.binding() else {
        return;
    };
    let layout = pipeline_cache.get_bind_group_layout(&pipeline.particles_layout);
    for extracted in &emitters {
        if extracted.instances.is_empty() || bind_groups.0.contains_key(&extracted.texture) {
            continue;
        }
        let Some(image) = images.get(extracted.texture) else {
            continue;
        };
        let bind_group = device.create_bind_group(
            "particle_bind_group",
            &layout,
            &BindGroupEntries::sequential((instances.clone(), &image.texture_view, &image.sampler)),
        );
        bind_groups.0.insert(extracted.texture, bind_group);
    }
}

fn queue_particles(
    pipeline_cache: Res<PipelineCache>,
    draw_functions: Res<DrawFunctions<Transparent3d>>,
    pipeline: Res<ParticlePipeline>,
    mut pipelines: ResMut<SpecializedRenderPipelines<ParticlePipeline>>,
    emitters: Query<&ExtractedParticles>,
    images: Res<RenderAssets<GpuImage>>,
    mut phases: ResMut<ViewSortedRenderPhases<Transparent3d>>,
    views: Query<(&ExtractedView, &RenderVisibleEntities, &Msaa), With<ExtractedCamera>>,
) {
    let Some(draw_function) = draw_functions.read().get_id::<DrawParticles>() else {
        return;
    };
    for (view, visible, msaa) in &views {
        let Some(phase) = phases.get_mut(&view.retained_view_entity) else {
            continue;
        };
        // Specialized for every view and blend, emitters in it or not, so that the pipelines are
        // compiled when the view first renders, not mid-play when the first emitter comes into it.
        let mut specialize = |blend| {
            pipelines.specialize(
                &pipeline_cache,
                &pipeline,
                ParticlePipelineKey {
                    target_format: view.target_format,
                    samples: msaa.samples(),
                    blend,
                },
            )
        };
        let alpha = specialize(ParticleBlend::Alpha);
        let additive = specialize(ParticleBlend::Additive);
        let Some(visible) = visible.get::<ParticleEmitter>() else {
            continue;
        };
        for (render_entity, main_entity) in visible.iter_visible() {
            let Ok(extracted) = emitters.get(*render_entity) else {
                continue;
            };
            if extracted.instances.is_empty() || images.get(extracted.texture).is_none() {
                continue;
            }
            phase.add_transient(Transparent3d {
                sorting_info: TransparentSortingInfo3d::Sorted {
                    mesh_center: extracted.center,
                    depth_bias: 0.,
                },
                distance: 0.,
                pipeline: match extracted.blend {
                    ParticleBlend::Alpha => alpha,
                    ParticleBlend::Additive => additive,
                },
                entity: (*render_entity, *main_entity),
                draw_function,
                batch_range: 0..1,
                extra_index: PhaseItemExtraIndex::None,
                indexed: false,
            });
        }
    }
}

type DrawParticles = (SetItemPipeline, DrawParticlesCommand);

struct DrawParticlesCommand;

impl<P: PhaseItem> RenderCommand<P> for DrawParticlesCommand {
    type Param = SRes<ParticleBindGroups>;
    type ViewQuery = (Read<ViewUniformOffset>, Read<ParticleViewBindGroup>);
    type ItemQuery = (Read<ExtractedParticles>, Read<ParticleBatch>);

    fn render<'w>(
        _item: &P,
        (view_offset, view_bind_group): ROQueryItem<'w, '_, Self::ViewQuery>,
        emitter: Option<ROQueryItem<'w, '_, Self::ItemQuery>>,
        bind_groups: SystemParamItem<'w, '_, Self::Param>,
        pass: &mut TrackedRenderPass<'w>,
    ) -> RenderCommandResult {
        let Some((extracted, batch)) = emitter else {
            return RenderCommandResult::Skip;
        };
        let Some(bind_group) = bind_groups.into_inner().0.get(&extracted.texture) else {
            return RenderCommandResult::Skip;
        };
        pass.set_bind_group(0, &view_bind_group.0, &[view_offset.offset]);
        pass.set_bind_group(1, bind_group, &[]);
        // Two triangles a particle, their corners made in the vertex shader.
        pass.draw(0..6, batch.0.clone());
        RenderCommandResult::Success
    }
}

#[derive(Resource)]
struct ParticlePipeline {
    view_layout: BindGroupLayoutDescriptor,
    particles_layout: BindGroupLayoutDescriptor,
    shader: Handle<Shader>,
}

impl FromWorld for ParticlePipeline {
    fn from_world(world: &mut World) -> Self {
        let view_layout = BindGroupLayoutDescriptor::new(
            "particle_view_bind_group_layout",
            &BindGroupLayoutEntries::single(
                ShaderStages::VERTEX,
                uniform_buffer::<ViewUniform>(true),
            ),
        );
        let particles_layout = BindGroupLayoutDescriptor::new(
            "particle_bind_group_layout",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::VERTEX_FRAGMENT,
                (
                    storage_buffer_read_only::<ParticleInstance>(false),
                    texture_2d(TextureSampleType::Float { filterable: true }),
                    sampler(SamplerBindingType::Filtering),
                ),
            ),
        );
        let shader = world
            .resource::<AssetServer>()
            .load("embedded://panoply_particles/particles.wesl");
        Self {
            view_layout,
            particles_layout,
            shader,
        }
    }
}

#[derive(Hash, PartialEq, Eq, Clone, Copy)]
struct ParticlePipelineKey {
    target_format: TextureFormat,
    samples: u32,
    blend: ParticleBlend,
}

/// Additive as faery drew it: the colour scaled by its alpha and added, the target's alpha kept.
const ADDITIVE: BlendState = BlendState {
    color: BlendComponent {
        src_factor: BlendFactor::SrcAlpha,
        dst_factor: BlendFactor::One,
        operation: BlendOperation::Add,
    },
    alpha: BlendComponent {
        src_factor: BlendFactor::Zero,
        dst_factor: BlendFactor::One,
        operation: BlendOperation::Add,
    },
};

impl SpecializedRenderPipeline for ParticlePipeline {
    type Key = ParticlePipelineKey;

    fn specialize(&self, key: Self::Key) -> RenderPipelineDescriptor {
        RenderPipelineDescriptor {
            label: Some("particle_pipeline".into()),
            layout: vec![self.view_layout.clone(), self.particles_layout.clone()],
            vertex: VertexState {
                shader: self.shader.clone(),
                ..default()
            },
            primitive: PrimitiveState {
                cull_mode: None,
                ..default()
            },
            depth_stencil: Some(DepthStencilState {
                format: CORE_3D_DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                // Reverse Z: nearer is greater.
                depth_compare: Some(CompareFunction::GreaterEqual),
                stencil: default(),
                bias: default(),
            }),
            multisample: MultisampleState {
                count: key.samples,
                ..default()
            },
            fragment: Some(FragmentState {
                shader: self.shader.clone(),
                targets: vec![Some(ColorTargetState {
                    format: key.target_format,
                    blend: Some(match key.blend {
                        ParticleBlend::Alpha => BlendState::ALPHA_BLENDING,
                        ParticleBlend::Additive => ADDITIVE,
                    }),
                    write_mask: ColorWrites::ALL,
                })],
                ..default()
            }),
            ..default()
        }
    }
}
