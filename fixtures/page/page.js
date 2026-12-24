// The page's own script (`[web] script`): the tab counts the waves of its player's lamp.
frost.on('waved', said => { document.title = `Page: waved ${said.times}` })
