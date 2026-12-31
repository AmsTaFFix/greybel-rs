import { render } from 'preact';

import { HomePage } from './home-page.js';
import { ReleaseFeed } from './releases.js';

render(<HomePage feed={new ReleaseFeed()} />, document.getElementById('home')!);
