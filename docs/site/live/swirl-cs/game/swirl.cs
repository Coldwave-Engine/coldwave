compiled 0
wants Mote Transform
keeps 
stops 0 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20
schema Transform x:f32 y:f32
schema Rect w:f32 h:f32 color:i32 layer:i32
schema Sprite image:str frame:str w:f32 h:f32 src_x:i32 src_y:i32 src_w:i32 src_h:i32 tint:i32 flip_x:bool flip_y:bool layer:i32
schema Text text:str size:i32 color:i32 align:f32 layer:i32
schema Tilemap image:str tile:i32 tile_h:i32 legend:str rows:str layer:i32
schema Camera zoom:f32
schema Pass of:str threshold:f32 strength:f32
schema Screen
schema Opacity alpha:f32
schema Tint color:i32
schema Rotation angle:f32
schema Shadow color:i32 x:f32 y:f32
schema Pivot x:f32 y:f32
schema Blend add:f32
schema Slice left:i32 right:i32 top:i32 bottom:i32
schema YSort foot:f32
schema Scale x:f32 y:f32
schema Shape kind:str w:f32 h:f32 width:f32 from:f32 to:f32 dash:f32 color:i32 layer:i32
schema Repeat
schema Wrap w:f32 ellipsis:bool
schema Spin rate:f32 axis_x:f32 axis_y:f32 axis_z:f32
schema Emitter fired:i32 seed:i32 life:f32 speed:f32 spread:f32 gravity:f32 size:f32 size_end:f32 add:f32 color:i32 color_end:i32 layer:i32
schema Burst first:i32 count:i32 seed:i32 time:f32 life:f32 speed:f32 spread:f32 gravity:f32 size:f32 size_end:f32 add:f32 color:i32 color_end:i32 layer:i32
schema Follow of:str speed:f32 x:f32 y:f32
schema Clip name:str time:f32 speed:f32 frame:i32
schema Tween slot:i32 generation:i32 component:str field:str from:f32 to:f32 time:f32 seconds:f32 ease:str loop:str done:str
schema Parent of:str joint:str
schema Tags list:str
schema Mote spin:f32
