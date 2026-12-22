/** Jumps while speaking and always lands before stopping. */
export default {
  stylesheet: 'jump.css',

  mount(element) {
    element.addEventListener('animationiteration', (event) => {
      if (event.animationName === 'jump' && !element.classList.contains('wants-jump')) {
        element.classList.remove('jumping');
      }
    });
  },

  update(element, person) {
    const wantsJump = person.speaking && person.jump;
    element.classList.toggle('wants-jump', wantsJump);
    if (wantsJump) element.classList.add('jumping');
  },
};
