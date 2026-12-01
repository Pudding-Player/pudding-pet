using System;
using System.Runtime.InteropServices;

namespace PuddingPet;

internal static class P2lNative
{
    private const string Library = "p2l_runtime";
    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)] internal static extern uint p2l_abi_version();
    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)] internal static extern IntPtr p2l_rig_load(byte[] bytes, nuint length, byte[] error, nuint capacity);
    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)] internal static extern void p2l_rig_free(IntPtr rig);
    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)] internal static extern void p2l_canvas(IntPtr rig, out float width, out float height);
    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)] internal static extern void p2l_update(IntPtr rig, float delta);
    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)] internal static extern void p2l_behaviors(IntPtr rig, uint flags);
    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)] internal static extern void p2l_look_at(IntPtr rig, float x, float y);
    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)] internal static extern uint p2l_clip_count(IntPtr rig);
    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)] internal static extern IntPtr p2l_clip_id(IntPtr rig, uint index);
    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)] internal static extern void p2l_play(IntPtr rig, int index);
    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)] internal static extern uint p2l_expression_count(IntPtr rig);
    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)] internal static extern IntPtr p2l_expression_id(IntPtr rig, uint index);
    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)] internal static extern void p2l_expression(IntPtr rig, int index);
    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)] internal static extern uint p2l_texture_count(IntPtr rig);
    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)] internal static extern IntPtr p2l_texture_png(IntPtr rig, uint index, out nuint length, out uint width, out uint height);
    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)] internal static extern uint p2l_mesh_count(IntPtr rig);
    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)] internal static extern uint p2l_mesh_vertex_count(IntPtr rig, uint index);
    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)] internal static extern IntPtr p2l_mesh_uvs(IntPtr rig, uint index);
    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)] internal static extern IntPtr p2l_mesh_vertices(IntPtr rig, uint index);
    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)] internal static extern IntPtr p2l_mesh_indices(IntPtr rig, uint index, out uint count);
    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)] internal static extern int p2l_mesh_texture(IntPtr rig, uint index);
    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)] internal static extern int p2l_mesh_blend(IntPtr rig, uint index, [MarshalAs(UnmanagedType.I1)] out bool culling);
    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)] internal static extern uint p2l_mesh_masks(IntPtr rig, uint index, [Out] uint[]? masks, uint capacity, [MarshalAs(UnmanagedType.I1)] out bool inverted);
    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)] internal static extern float p2l_mesh_opacity(IntPtr rig, uint index);
    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)] internal static extern void p2l_mesh_colors(IntPtr rig, uint index, [Out] float[] multiply, [Out] float[] screen);
    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)] internal static extern uint p2l_render_commands(IntPtr rig, [Out] int[] commands, uint capacity);
}
