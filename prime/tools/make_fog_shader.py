# Builds src/shaders/fog_volumetric.wesl from Bevy 0.20.1's stock volumetric_fog.wesl.
# Same bindings + uniform (it replaces the stock embedded shader at runtime, see fog.rs),
# with three look fixes:
#   1. sky ambient is gathered per sample (density weighted) instead of once per pixel (hard box);
#      the per-volume `light_tint` now scales that ambient (crypt haze underground = dim).
#   2. self-shadow marched through the density texture toward the sun (2 taps) instead of
#      density x bounding radius, which blackened big boxes.
#   3. samples past the sun's shadow cascades count as lit (stock: unlit), so far mist glows.
# Re-run after a Bevy upgrade: python tools/make_fog_shader.py
import glob, os, sys
src = glob.glob(os.path.expanduser('~/.cargo/registry/src/*/bevy_pbr-0.20.1/src/volumetric_fog/volumetric_fog.wesl'))[0]
s = open(src, encoding='utf-8').read().replace('\r\n', '\n')

def rep(old, new):
    global s
    n = s.count(old)
    if n != 1:
        sys.exit('patch anchor found %d times: %r' % (n, old[:80]))
    s = s.replace(old, new)

# 1a. no hard-box ambient
rep('''    var accumulated_color = exp(-ray_length_view * (absorption + scattering)) * ambient_color *
        ambient_intensity;''',
'''    // WP: sky ambient is gathered per sample below (density weighted), never as a hard box.
    var accumulated_color = vec3(0.0);''')

# 2a. light direction in density-texture space, per light
rep('''        let depth_offset = (*light).shadow_depth_bias * L;''',
'''        let depth_offset = (*light).shadow_depth_bias * L;
        @if(DENSITY_TEXTURE)
        let Lu = mat3x3(uvw_from_world[0].xyz, uvw_from_world[1].xyz, uvw_from_world[2].xyz) * L;''')

# 3 + 2b. lit past the cascades; marched self-shadow; light_tint no longer tints the sun
rep('''            let cascade_index = get_cascade_index(light_index, P_view.z);
            let light_local = world_to_directional_light_local(
                light_index,
                cascade_index,
                vec4(P_world + depth_offset, 1.0)
            );

            // If we're outside the shadow map entirely, local light attenuation
            // is zero.
            var local_light_attenuation = f32(light_local.w != 0.0);

            // Otherwise, sample the shadow map to determine whether, and by how
            // much, this sample is in the light.
            if (local_light_attenuation != 0.0) {
                let cascade = &(*light).cascades[cascade_index];
                let array_index = i32((*light).depth_texture_base_index + cascade_index);
                local_light_attenuation =
                    sample_shadow_map_hardware(light_local.xy, light_local.z, array_index);
            }

            if (local_light_attenuation != 0.0) {
                let light_attenuation = exp(-density * bounding_radius * (absorption + scattering));
                var light_factors_per_step = fog_color * light_tint * light_attenuation *''',
'''            // WP: past the last cascade the sample counts as lit (stock: unlit).
            let cascade_index = get_cascade_index(light_index, P_view.z);
            var local_light_attenuation = 1.0;
            if (cascade_index < (*light).num_cascades) {
                let light_local = world_to_directional_light_local(
                    light_index,
                    cascade_index,
                    vec4(P_world + depth_offset, 1.0)
                );
                if (light_local.w != 0.0) {
                    let array_index = i32((*light).depth_texture_base_index + cascade_index);
                    local_light_attenuation =
                        sample_shadow_map_hardware(light_local.xy, light_local.z, array_index);
                }
            }

            if (local_light_attenuation != 0.0 && density > 0.0) {
                // WP: self-shadow marched toward the light through the density field
                // (taps at 1 m and 4 m covering 0-6 m) instead of density x bounding radius.
                var light_od = density * min(bounding_radius, 6.0);
                @if(DENSITY_TEXTURE) {
                    light_od = density_factor * (2.0 * light_tap(P_uvw + Lu * 1.0) + 4.0 * light_tap(P_uvw + Lu * 4.0));
                }
                let light_attenuation = exp(-light_od * (absorption + scattering));
                var light_factors_per_step = fog_color * light_attenuation *''')

# point lights: light_tint no longer tints them either
rep('''            let light_factors_per_step = fog_color * light_tint * light_attenuation *''',
'''            let light_factors_per_step = fog_color * light_attenuation *''')

# 1b. density-weighted sky ambient (scaled per volume by light_tint), after the point-light loop
rep('''            sample_color += light_color_per_step * local_light_attenuation;
        }
''',
'''            sample_color += light_color_per_step * local_light_attenuation;
        }

        // WP: sky ambient, density weighted; light_tint = this volume's ambient scale.
        sample_color += ambient_color * ambient_intensity * light_tint * fog_color * scattering *
            density * step_size_world;
''')

# helper: density tap for the self-shadow march (zero outside the box)
rep('''/// 1 / (4π)''',
'''@if(DENSITY_TEXTURE)
fn light_tap(uvw: vec3<f32>) -> f32 {
    if (any(uvw < vec3(0.0)) || any(uvw > vec3(1.0))) {
        return 0.0;
    }
    return textureSampleLevel(density_texture, density_sampler,
        uvw + volumetric_fog.density_texture_offset, 0.0).r;
}

/// 1 / (4π)''')

hdr = '// GENERATED by tools/make_fog_shader.py from bevy_pbr 0.20.1 volumetric_fog.wesl - edit the script, not this file.\n'
out = os.path.join(os.path.dirname(__file__), '..', 'src', 'shaders', 'fog_volumetric.wesl')
open(out, 'w', encoding='utf-8', newline='\n').write(hdr + s)
print('wrote', os.path.normpath(out), len(s), 'bytes')
