struct Frame {
    clock: vec4f, flock: vec4f, forces: vec4f, orbs: vec4f,
    look: vec4f, light: vec4f, view: vec4f,
    axis_x: vec4f, axis_y: vec4f, axis_z: vec4f,
    audio: vec4f, output: vec4f,
    particle_style: vec4f, particle_detail: vec4f, particle_color: vec4f, particle_light: vec4f, color_start: vec4f, color_end: vec4f,
    orb_style:vec4f, orb_shape:vec4f, orb_material:vec4f, orb_surface:vec4f, orb_light:vec4f, orb_color:vec4f, orb_tint:vec4f, orb_start:vec4f, orb_end:vec4f, camera:vec4f, behavior:vec4f, dynamics:vec4f, field:vec4f, circulation:vec4f, paths:vec4f, path_style:vec4f, path_clock:vec4f, orb_field:vec4f, orb_barrier:vec4f, orb_optics:vec4f, orb_corona:vec4f, orb_flare:vec4f, orb_colors:array<vec4f,5>, orb_cluster:vec4f, orb_poses:array<vec4f,5>, orb_previous:array<vec4f,5>, orb_motion:array<vec4f,5>, particle_palette:vec4f, particle_stops:array<vec4f,8>, particle_physics:vec4f, field_contact:vec4f, particle_positions:array<vec4f,2>,
}
