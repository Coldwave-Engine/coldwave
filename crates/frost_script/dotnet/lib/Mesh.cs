// Meshes a script builds, as Luau's `mesh.make` and `mesh.rewrite`: kept in the world by
// name, which a `Mesh`'s `File` names. Written when the step returns, as every write.
//
// This file is kept in the generator as text (`Generator.cs`) and added to every script
// as it compiles, as one the engine wrote.
namespace Coldwave
{
    /// The meshes of a 3D world that scripts build.
    public static unsafe class Mesh
    {
        /// Builds the mesh `name`, or makes it again: `points` three numbers a corner,
        /// `triangles` three corners each, counted from 0, and if given one normal (three
        /// numbers), one uv (two) and one colour (`0xRRGGBB`) a corner. No points: removed.
        public static void Make(string name, float[] points, int[] triangles, float[]? normals = null, float[]? uvs = null, int[]? colors = null, [System.Runtime.CompilerServices.CallerLineNumber] int line = 0)
        {
            System.ArgumentNullException.ThrowIfNull(points);
            System.ArgumentNullException.ThrowIfNull(triangles);
            Writes.Mesh(Calls.MeshMake, name, line, points, triangles, normals, uvs, colors);
        }

        /// New places for the corners of the mesh `name`, as many as it has, and their
        /// normals if given, keeping its triangles, uvs and colours.
        public static void Rewrite(string name, float[] points, float[]? normals = null, [System.Runtime.CompilerServices.CallerLineNumber] int line = 0)
        {
            System.ArgumentNullException.ThrowIfNull(points);
            Writes.Mesh(Calls.MeshRewrite, name, line, points, null, normals, null, null);
        }
    }
}
